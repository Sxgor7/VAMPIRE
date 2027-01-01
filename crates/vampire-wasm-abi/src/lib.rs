//! EffectCraft WebAssembly ABI 1 & ABI 2 Runtime Shim + Export Macro.
//!
//! Ensures zero external imports (`no println`, `no getrandom`, `no std::time`),
//! deterministic premultiplied RGBA `f32` rendering, 8-byte aligned reusable buffer
//! allocation, and clean ABI 2 neighboring-frame unpacking (`prev` & `next`).

use std::cell::RefCell;
use std::sync::OnceLock;
use vampire_core::{BufferPool, FrameCtx, FrameSlice};
use vampire_effects::{EffectRenderCtx, VampireEffect};

thread_local! {
    static ALLOC_BUF: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static POOL: RefCell<BufferPool> = RefCell::new(BufferPool::new());
}

static MANIFEST_CACHE: OnceLock<String> = OnceLock::new();

pub fn cached_manifest_bytes<E: VampireEffect>(effect: &E) -> &'static [u8] {
    MANIFEST_CACHE
        .get_or_init(|| effect.manifest().to_manifest_json())
        .as_bytes()
}

/// 8-byte aligned reusable scratch buffer for EffectCraft host parameter + pixel transfers.
pub fn ec_alloc_impl(bytes: i32) -> i32 {
    ALLOC_BUF.with(|cell| {
        let mut buf = cell.borrow_mut();
        let words = (bytes.max(0) as usize).div_ceil(8);
        if buf.len() < words {
            buf.resize(words, 0);
        }
        buf.as_mut_ptr() as i32
    })
}

/// Executes an ABI 1 render call inside the EffectCraft host buffer.
///
/// # Safety
/// Pointers must belong to the buffer allocated by `ec_alloc` for this thread.
pub unsafe fn run_abi1<E: VampireEffect>(
    effect: &E,
    pixels_ptr: i32,
    width: i32,
    height: i32,
    params_ptr: i32,
    nparams: i32,
    time: f64,
    scale: f64,
) -> i32 {
    if width <= 0 || height <= 0 || nparams < 0 || pixels_ptr == 0 {
        return 1;
    }
    let w = width as usize;
    let h = height as usize;
    let expected = effect.manifest().total_flat_slots();
    if (nparams as usize) < expected {
        return 2;
    }
    let px_count = match w.checked_mul(h) {
        Some(n) => n,
        None => return 3,
    };
    let params = unsafe { std::slice::from_raw_parts(params_ptr as *const f64, nparams as usize) };
    let pixels =
        unsafe { std::slice::from_raw_parts_mut(pixels_ptr as *mut [f32; 4], px_count) };

    POOL.with(|pool_cell| {
        let mut pool = pool_cell.borrow_mut();
        let mut ctx = EffectRenderCtx {
            frame: FrameCtx::new(w, h, time, scale),
            prev: None,
            next: None,
            secondary: None,
            pool: &mut pool,
        };
        match effect.render(&mut ctx, params, pixels) {
            Ok(()) => 0,
            Err(code) => code,
        }
    })
}

/// Executes an ABI 2 render call with neighboring frames (`prev`, `next`, `flags`).
///
/// # Safety
/// Pointers must belong to the buffer allocated by `ec_alloc` for this thread.
#[allow(clippy::too_many_arguments)]
pub unsafe fn run_abi2<E: VampireEffect>(
    effect: &E,
    pixels_ptr: i32,
    width: i32,
    height: i32,
    params_ptr: i32,
    nparams: i32,
    time: f64,
    scale: f64,
    prev_ptr: i32,
    prev_time: f64,
    next_ptr: i32,
    next_time: f64,
    flags: i32,
) -> i32 {
    if width <= 0 || height <= 0 || nparams < 0 || pixels_ptr == 0 {
        return 1;
    }
    let w = width as usize;
    let h = height as usize;
    let expected = effect.manifest().total_flat_slots();
    if (nparams as usize) < expected {
        return 2;
    }
    let px_count = match w.checked_mul(h) {
        Some(n) => n,
        None => return 3,
    };
    let params = unsafe { std::slice::from_raw_parts(params_ptr as *const f64, nparams as usize) };
    let pixels =
        unsafe { std::slice::from_raw_parts_mut(pixels_ptr as *mut [f32; 4], px_count) };

    let has_prev = (flags & 1) != 0 && prev_ptr != 0;
    let has_next = (flags & 2) != 0 && next_ptr != 0;
    let prev_slice = if has_prev {
        let s = unsafe { std::slice::from_raw_parts(prev_ptr as *const [f32; 4], px_count) };
        Some(FrameSlice::new(w, h, s))
    } else {
        None
    };
    let next_slice = if has_next {
        let s = unsafe { std::slice::from_raw_parts(next_ptr as *const [f32; 4], px_count) };
        Some(FrameSlice::new(w, h, s))
    } else {
        None
    };

    let mut frame = FrameCtx::new(w, h, time, scale);
    frame.has_prev = has_prev;
    frame.prev_time = prev_time;
    frame.has_next = has_next;
    frame.next_time = next_time;

    POOL.with(|pool_cell| {
        let mut pool = pool_cell.borrow_mut();
        let mut ctx = EffectRenderCtx {
            frame,
            prev: prev_slice,
            next: next_slice,
            secondary: None,
            pool: &mut pool,
        };
        match effect.render(&mut ctx, params, pixels) {
            Ok(()) => 0,
            Err(code) => code,
        }
    })
}

/// Declares EffectCraft WebAssembly ABI 1 exports for a single `VampireEffect` unit struct.
#[macro_export]
macro_rules! export_effectcraft_abi1 {
    ($effect_expr:expr) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn ec_api_version() -> i32 {
            1
        }
        #[unsafe(no_mangle)]
        pub extern "C" fn ec_manifest_ptr() -> i32 {
            $crate::cached_manifest_bytes(&$effect_expr).as_ptr() as i32
        }
        #[unsafe(no_mangle)]
        pub extern "C" fn ec_manifest_len() -> i32 {
            $crate::cached_manifest_bytes(&$effect_expr).len() as i32
        }
        #[unsafe(no_mangle)]
        pub extern "C" fn ec_alloc(bytes: i32) -> i32 {
            $crate::ec_alloc_impl(bytes)
        }
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn ec_render(
            pixels: i32,
            width: i32,
            height: i32,
            params: i32,
            nparams: i32,
            time: f64,
            scale: f64,
        ) -> i32 {
            unsafe {
                $crate::run_abi1(&$effect_expr, pixels, width, height, params, nparams, time, scale)
            }
        }
    };
}

/// Declares EffectCraft WebAssembly ABI 2 exports (with neighboring `prev`/`next` frames).
#[macro_export]
macro_rules! export_effectcraft_abi2 {
    ($effect_expr:expr) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn ec_api_version() -> i32 {
            2
        }
        #[unsafe(no_mangle)]
        pub extern "C" fn ec_manifest_ptr() -> i32 {
            $crate::cached_manifest_bytes(&$effect_expr).as_ptr() as i32
        }
        #[unsafe(no_mangle)]
        pub extern "C" fn ec_manifest_len() -> i32 {
            $crate::cached_manifest_bytes(&$effect_expr).len() as i32
        }
        #[unsafe(no_mangle)]
        pub extern "C" fn ec_alloc(bytes: i32) -> i32 {
            $crate::ec_alloc_impl(bytes)
        }
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn ec_render2(
            pixels: i32,
            width: i32,
            height: i32,
            params: i32,
            nparams: i32,
            time: f64,
            scale: f64,
            prev: i32,
            prev_time: f64,
            next: i32,
            next_time: f64,
            flags: i32,
        ) -> i32 {
            unsafe {
                $crate::run_abi2(
                    &$effect_expr,
                    pixels,
                    width,
                    height,
                    params,
                    nparams,
                    time,
                    scale,
                    prev,
                    prev_time,
                    next,
                    next_time,
                    flags,
                )
            }
        }
    };
}
