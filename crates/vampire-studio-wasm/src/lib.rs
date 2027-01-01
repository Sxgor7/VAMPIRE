//! Unified zero-import WebAssembly core for VAMPIRE Studio's deterministic CPU fallback engine.
//!
//! Exposes all 54 VAMPIRE effects and 10 presets with leak-free reusable memory slots so the
//! browser UI can execute every effect identically on CPU when WebGL2/WebGPU is toggled off.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;
use vampire_core::color::{premul, unpremul};
use vampire_core::{BufferPool, FrameCtx, FrameSlice};
use vampire_effects::{EffectRenderCtx, VampireEffect, all_effects};
use vampire_presets::builtin_presets;

struct StudioState {
    effects: Vec<Box<dyn VampireEffect>>,
    by_id: HashMap<&'static str, usize>,
    pool: BufferPool,
    slots: [Vec<u8>; 5],
    px_a: Vec<[f32; 4]>,
    px_b: Vec<[f32; 4]>,
    px_prev: Vec<[f32; 4]>,
}

impl StudioState {
    fn new() -> Self {
        let effects = all_effects();
        let mut by_id = HashMap::new();
        for (i, e) in effects.iter().enumerate() {
            by_id.insert(e.manifest().id, i);
        }
        Self {
            effects,
            by_id,
            pool: BufferPool::new(),
            slots: Default::default(),
            px_a: Vec::new(),
            px_b: Vec::new(),
            px_prev: Vec::new(),
        }
    }
}

thread_local! {
    static STATE: RefCell<StudioState> = RefCell::new(StudioState::new());
}

static MANIFESTS_JSON: OnceLock<String> = OnceLock::new();
static PRESETS_JSON: OnceLock<String> = OnceLock::new();

fn manifests_bytes() -> &'static [u8] {
    MANIFESTS_JSON
        .get_or_init(|| {
            let mut out = String::from("[");
            for (i, fx) in all_effects().iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&fx.manifest().to_manifest_json());
            }
            out.push(']');
            out
        })
        .as_bytes()
}

fn presets_bytes() -> &'static [u8] {
    PRESETS_JSON
        .get_or_init(|| serde_json::to_string(&builtin_presets()).unwrap_or_else(|_| "[]".into()))
        .as_bytes()
}

#[unsafe(no_mangle)]
pub extern "C" fn vs_effect_count() -> i32 {
    all_effects().len() as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn vs_manifests_ptr() -> i32 {
    manifests_bytes().as_ptr() as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn vs_manifests_len() -> i32 {
    manifests_bytes().len() as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn vs_presets_ptr() -> i32 {
    presets_bytes().as_ptr() as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn vs_presets_len() -> i32 {
    presets_bytes().len() as i32
}

/// Returns an 8-byte-aligned reusable buffer pointer for slots `0..=4`:
/// - `0`: Primary RGBA u8 pixels
/// - `1`: Secondary / Next clip RGBA u8 pixels
/// - `2`: Previous frame RGBA u8 pixels
/// - `3`: Flat f64 parameters
/// - `4`: UTF-8 Effect ID string
#[unsafe(no_mangle)]
pub extern "C" fn vs_slot_ptr(slot: i32, min_bytes: i32) -> i32 {
    let idx = slot as usize;
    if idx >= 5 || min_bytes < 0 {
        return 0;
    }
    STATE.with(|cell| {
        let mut st = cell.borrow_mut();
        // Round up + align to 8 bytes by allocating Vec<u8> cleanly
        let need = (min_bytes as usize).max(8);
        let buf = &mut st.slots[idx];
        if buf.len() < need {
            buf.resize(need, 0);
        }
        buf.as_ptr() as i32
    })
}

fn decode_u8_to_premul(src: &[u8], dst: &mut Vec<[f32; 4]>, px_count: usize) {
    dst.resize(px_count, [0.0; 4]);
    let inv = 1.0 / 255.0;
    for i in 0..px_count {
        let o = i * 4;
        let a = src[o + 3] as f32 * inv;
        let r = src[o] as f32 * inv;
        let g = src[o + 1] as f32 * inv;
        let b = src[o + 2] as f32 * inv;
        dst[i] = premul([r, g, b], a);
    }
}

fn encode_premul_to_u8(src: &[[f32; 4]], dst: &mut [u8], px_count: usize) {
    for i in 0..px_count {
        let (rgb, a) = unpremul(src[i]);
        let o = i * 4;
        dst[o] = (rgb[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        dst[o + 1] = (rgb[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        dst[o + 2] = (rgb[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        dst[o + 3] = (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    }
}

/// Renders an effect in-place on slot 0 (`RGBA8` canvas pixels).
/// `flags & 1` = slot 1 holds secondary/next clip, `flags & 2` = slot 2 holds prev frame.
#[unsafe(no_mangle)]
pub extern "C" fn vs_render_u8(
    effect_id_len: i32,
    width: i32,
    height: i32,
    nparams: i32,
    time: f64,
    scale: f64,
    flags: i32,
) -> i32 {
    if width <= 0 || height <= 0 || effect_id_len <= 0 || nparams < 0 {
        return 1;
    }
    let w = width as usize;
    let h = height as usize;
    let px_count = match w.checked_mul(h) {
        Some(n) => n,
        None => return 2,
    };
    let byte_len = px_count.saturating_mul(4);
    let id_len = effect_id_len as usize;
    let p_count = nparams as usize;

    STATE.with(|cell| {
        let mut st = cell.borrow_mut();
        if st.slots[4].len() < id_len
            || st.slots[0].len() < byte_len
            || st.slots[3].len() < p_count * 8
        {
            return 3;
        }
        let id_str = match std::str::from_utf8(&st.slots[4][..id_len]) {
            Ok(s) => s.to_string(),
            Err(_) => return 4,
        };
        let fx_idx = match st.by_id.get(id_str.as_str()).copied() {
            Some(idx) => idx,
            None => return 5,
        };

        let mut params = Vec::with_capacity(p_count);
        for c in st.slots[3][..p_count * 8].chunks_exact(8) {
            params.push(f64::from_le_bytes(c.try_into().unwrap()));
        }

        let StateBorrow {
            effects,
            pool,
            slots,
            px_a,
            px_b,
            px_prev,
        } = StateBorrow::from(&mut *st);

        decode_u8_to_premul(&slots[0], px_a, px_count);

        let has_sec = (flags & 1) != 0 && slots[1].len() >= byte_len;
        if has_sec {
            decode_u8_to_premul(&slots[1], px_b, px_count);
        }
        let has_prev = (flags & 2) != 0 && slots[2].len() >= byte_len;
        if has_prev {
            decode_u8_to_premul(&slots[2], px_prev, px_count);
        }

        let mut fctx = FrameCtx::new(w, h, time, scale);
        fctx.has_prev = has_prev;
        fctx.has_next = has_sec;

        let prev_slice = if has_prev {
            Some(FrameSlice::new(w, h, px_prev))
        } else {
            None
        };
        let sec_slice = if has_sec {
            Some(FrameSlice::new(w, h, px_b))
        } else {
            None
        };

        let mut ctx = EffectRenderCtx {
            frame: fctx,
            prev: prev_slice,
            next: sec_slice,
            secondary: sec_slice,
            pool,
        };

        if let Err(code) = effects[fx_idx].render(&mut ctx, &params, px_a) {
            return code;
        }
        encode_premul_to_u8(px_a, &mut slots[0][..byte_len], px_count);
        0
    })
}

struct StateBorrow<'a> {
    effects: &'a [Box<dyn VampireEffect>],
    pool: &'a mut BufferPool,
    slots: &'a mut [Vec<u8>; 5],
    px_a: &'a mut Vec<[f32; 4]>,
    px_b: &'a mut Vec<[f32; 4]>,
    px_prev: &'a mut Vec<[f32; 4]>,
}

impl<'a> StateBorrow<'a> {
    fn from(st: &'a mut StudioState) -> Self {
        Self {
            effects: &st.effects,
            pool: &mut st.pool,
            slots: &mut st.slots,
            px_a: &mut st.px_a,
            px_b: &mut st.px_b,
            px_prev: &mut st.px_prev,
        }
    }
}
