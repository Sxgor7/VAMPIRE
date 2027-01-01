//! Category E: Cinematic Effects.

use crate::{EffectRenderCtx, VampireEffect};
use vampire_core::color::{
    clamp01, linear_to_srgb, luma, premul, srgb_to_linear, unpremul,
};
use vampire_core::noise::{fbm_3d, hash2, hash_u32, value_noise_2d};
use vampire_core::FrameSlice;
use vampire_params::{EffectManifest, FlatReader, ParamDef};

const CAT_CINEMATIC: &str = "VAMPIRE Cinematic";
const VIGNETTE_MODES: &[&str] = &["Normal / Tint", "Multiply", "Soft Light"];
const GATE_RATIOS: &[&str] = &[
    "2.39:1 Scope",
    "2.00:1 Univisium",
    "1.85:1 Flat",
    "1.33:1 Academy",
    "Custom Ratio",
];
const FLICKER_WAVES: &[&str] = &[
    "Organic Candle / Film",
    "Fluorescent Hum",
    "Paparazzi Strobe",
];

pub fn register(out: &mut Vec<Box<dyn VampireEffect>>) {
    out.push(Box::new(FilmDamage));
    out.push(Box::new(DustAndScratches));
    out.push(Box::new(LightFlicker));
    out.push(Box::new(CinematicVignette));
    out.push(Box::new(FilmGate));
    out.push(Box::new(Exposure));
    out.push(Box::new(ColorBleed));
    out.push(Box::new(AtmosphericHaze));
}

#[inline]
fn mix_premul(a: [f32; 4], b: [f32; 4], m: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * m,
        a[1] + (b[1] - a[1]) * m,
        a[2] + (b[2] - a[2]) * m,
        a[3] + (b[3] - a[3]) * m,
    ]
}

// ---------------------------------------------------------------------------
// 1. VAMPIRE Film Damage (ABI 2)
// ---------------------------------------------------------------------------

pub struct FilmDamage;

static FILM_DAMAGE_PARAMS: &[ParamDef] = &[
    ParamDef::slider("scratches", "Vertical Scratches (%)", 35.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("dust", "Dust & Hairs (%)", 38.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("flicker", "Gate Flicker (%)", 18.0, 0.0, 100.0, 0.0, 80.0, 1),
    ParamDef::slider("weave", "Gate Weave (px)", 1.5, 0.0, 20.0, 0.0, 8.0, 2),
    ParamDef::slider("sepia", "Warm Sepia / Fade (%)", 25.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("grain", "Print Grain (%)", 22.0, 0.0, 100.0, 0.0, 80.0, 1),
    ParamDef::slider("seed", "Seed", 1968.0, 0.0, 10000.0, 0.0, 5000.0, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static FILM_DAMAGE_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.cinematic.film_damage",
    name: "VAMPIRE Film Damage",
    category: CAT_CINEMATIC,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Celluloid print damage with vertical emulsion scratches, dust specks, hairs, projector gate weave, brightness flicker, and warm stock fade.",
    abi_version: 2,
    params: FILM_DAMAGE_PARAMS,
};

impl VampireEffect for FilmDamage {
    fn manifest(&self) -> &'static EffectManifest {
        &FILM_DAMAGE_MANIFEST
    }

    fn render(
        &self,
        ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let scratches = r.f32_clamped(35.0, 0.0, 100.0) / 100.0;
        let dust = r.f32_clamped(38.0, 0.0, 100.0) / 100.0;
        let flicker = r.f32_clamped(18.0, 0.0, 100.0) / 100.0;
        let weave = ctx.frame.px(r.f32_clamped(1.5, 0.0, 40.0));
        let sepia = r.f32_clamped(25.0, 0.0, 100.0) / 100.0;
        let grain = r.f32_clamped(22.0, 0.0, 100.0) / 100.0;
        let seed = r.f32_clamped(1968.0, 0.0, 100000.0) as u32;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        let enabled = r.bool(true);

        if !enabled || mix <= 1e-4 {
            return Ok(());
        }

        let w = ctx.frame.width;
        let h = ctx.frame.height;
        let t_sec = ctx.frame.time as f32;
        let frame_tick = (t_sec * 24.0).floor() as u32;
        let slow_tick = frame_tick / 3;

        // Projector weave & gate flicker per-frame
        let wx = ((value_noise_2d(t_sec * 9.0, 1.0, seed) - 0.5) * 2.0) * weave;
        let wy = ((value_noise_2d(t_sec * 11.0, 7.0, seed ^ 51) - 0.5) * 2.0) * weave;
        let f_wave = (value_noise_2d(t_sec * 18.0, 3.0, seed ^ 99) - 0.48) * 2.0;
        let flicker_mul = (1.0 + f_wave * 0.28 * flicker).clamp(0.45, 1.55);

        // Precompute sparse vertical scratch tracks (up to 16 active scratches per frame)
        let scratch_count = ((scratches * 16.0).round() as usize).clamp(0, 16);
        let mut scratch_x = [0.0f32; 16];
        let mut scratch_w = [1.0f32; 16];
        let mut scratch_bright = [true; 16];
        let mut scratch_alpha = [0.0f32; 16];
        for i in 0..scratch_count {
            let track_id = (i as u32).wrapping_add(slow_tick.wrapping_mul(37)).wrapping_add(seed);
            let h0 = hash_u32(track_id);
            let drift = value_noise_2d(t_sec * 2.5, i as f32 * 5.1, seed) - 0.5;
            scratch_x[i] = ((h0 & 0xFFFF) as f32 / 65535.0 + drift * 0.04).clamp(0.0, 1.0) * w as f32;
            scratch_w[i] = (0.7 + (((h0 >> 16) & 0xFF) as f32 / 255.0) * 1.8) * ctx.frame.px(1.0);
            scratch_bright[i] = ((h0 >> 24) & 1) == 1;
            scratch_alpha[i] = (0.25 + (((h0 >> 25) & 0x7F) as f32 / 127.0) * 0.65) * scratches;
        }

        let src_buf = ctx.pool.acquire_copy(w, h, pixels);
        let src = FrameSlice::new(w, h, &src_buf.pixels);

        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                let base = src.sample_bilinear(x as f32 - wx, y as f32 - wy, vampire_core::EdgeMode::Clamp);
                let (mut rgb, a) = unpremul(base);
                if a <= 1e-6 {
                    pixels[idx] = base;
                    continue;
                }

                // Warm sepia / print lift + flicker in linear domain
                let mut lin = srgb_to_linear(rgb);
                lin[0] *= flicker_mul;
                lin[1] *= flicker_mul;
                lin[2] *= flicker_mul;
                if sepia > 1e-4 {
                    let y_lum = luma(lin);
                    let warm = [y_lum * 1.15 + 0.015, y_lum * 0.98 + 0.008, y_lum * 0.74];
                    lin[0] += (warm[0] - lin[0]) * sepia * 0.65;
                    lin[1] += (warm[1] - lin[1]) * sepia * 0.65;
                    lin[2] += (warm[2] - lin[2]) * sepia * 0.65;
                }
                rgb = linear_to_srgb(lin);

                // Print grain
                if grain > 1e-4 {
                    let g_n = hash2(x as i32, y as i32, frame_tick.wrapping_add(seed)) - 0.5;
                    let g_amt = g_n * grain * 0.14;
                    rgb[0] = clamp01(rgb[0] + g_amt);
                    rgb[1] = clamp01(rgb[1] + g_amt);
                    rgb[2] = clamp01(rgb[2] + g_amt * 1.1);
                }

                // Vertical scratches
                for i in 0..scratch_count {
                    let jitter = (value_noise_2d(y as f32 * 0.03, frame_tick as f32 + i as f32, seed) - 0.5) * 4.0;
                    let dist = ((x as f32) - (scratch_x[i] + jitter)).abs();
                    if dist < scratch_w[i] {
                        let falloff = (1.0 - dist / scratch_w[i]) * scratch_alpha[i];
                        if scratch_bright[i] {
                            rgb[0] = rgb[0] + (1.0 - rgb[0]) * falloff * 0.85;
                            rgb[1] = rgb[1] + (0.98 - rgb[1]) * falloff * 0.85;
                            rgb[2] = rgb[2] + (0.92 - rgb[2]) * falloff * 0.85;
                        } else {
                            let keep = 1.0 - falloff * 0.82;
                            rgb[0] *= keep;
                            rgb[1] *= keep;
                            rgb[2] *= keep;
                        }
                    }
                }

                // Sparse dust & micro-specks + blotch blobs on grid
                if dust > 1e-4 {
                    let cell = 48.0 * ctx.frame.px(1.0).max(0.5);
                    let cx = (x as f32 / cell).floor() as i32;
                    let cy = (y as f32 / cell).floor() as i32;
                    let h_cell = hash_u32(
                        (cx as u32)
                            .wrapping_mul(73856093)
                            ^ (cy as u32).wrapping_mul(19349663)
                            ^ frame_tick.wrapping_mul(83492791)
                            ^ seed,
                    );
                    let thresh = (dust * 0.14 * 65535.0) as u32;
                    if (h_cell & 0xFFFF) < thresh {
                        let px_in = x as f32 - (cx as f32 + 0.25 + ((h_cell >> 16) & 0xF) as f32 / 30.0) * cell;
                        let py_in = y as f32 - (cy as f32 + 0.25 + ((h_cell >> 20) & 0xF) as f32 / 30.0) * cell;
                        let r_dust = (1.2 + ((h_cell >> 24) & 0x7) as f32 * 0.45) * ctx.frame.px(1.0);
                        let d2 = px_in * px_in + py_in * py_in;
                        if d2 < r_dust * r_dust {
                            let k = (1.0 - (d2.sqrt() / r_dust)) * dust.min(1.0);
                            if ((h_cell >> 28) & 1) == 0 {
                                // dark speck
                                rgb[0] *= 1.0 - 0.85 * k;
                                rgb[1] *= 1.0 - 0.85 * k;
                                rgb[2] *= 1.0 - 0.85 * k;
                            } else {
                                // bright flash dust
                                rgb[0] += (0.98 - rgb[0]) * 0.8 * k;
                                rgb[1] += (0.95 - rgb[1]) * 0.8 * k;
                                rgb[2] += (0.88 - rgb[2]) * 0.8 * k;
                            }
                        }
                    }
                }

                let out = premul(rgb, a);
                pixels[idx] = mix_premul(src.pixels[idx], out, mix);
            }
        }

        ctx.pool.release(src_buf);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 2. VAMPIRE Dust and Scratches (ABI 1)
// ---------------------------------------------------------------------------

pub struct DustAndScratches;

static DUST_SCRATCH_PARAMS: &[ParamDef] = &[
    ParamDef::slider("radius", "Radius (px)", 3.0, 1.0, 16.0, 1.0, 10.0, 1),
    ParamDef::slider("threshold", "Threshold", 0.12, 0.0, 1.0, 0.01, 0.6, 3),
    ParamDef::slider("detail_protect", "Edge Preserve", 0.5, 0.0, 1.0, 0.0, 1.0, 2),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static DUST_SCRATCH_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.cinematic.dust_and_scratches",
    name: "VAMPIRE Dust and Scratches",
    category: CAT_CINEMATIC,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Impulse dust and scratch cleanup using adaptive neighborhood median replacement.",
    abi_version: 1,
    params: DUST_SCRATCH_PARAMS,
};

impl VampireEffect for DustAndScratches {
    fn manifest(&self) -> &'static EffectManifest {
        &DUST_SCRATCH_MANIFEST
    }

    fn render(
        &self,
        ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let radius = ctx.frame.px(r.f32_clamped(3.0, 1.0, 16.0)).round().clamp(1.0, 10.0) as isize;
        let threshold = r.f32_clamped(0.12, 0.0, 1.0);
        let detail_protect = r.f32_clamped(0.5, 0.0, 1.0);
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        let enabled = r.bool(true);

        if !enabled || mix <= 1e-4 {
            return Ok(());
        }

        let w = ctx.frame.width;
        let h = ctx.frame.height;
        let src = ctx.pool.acquire_copy(w, h, pixels);

        // 8-tap cross+diagonal ring at offset `radius` and `radius/2` to estimate impulse-free median
        let r_inner = (radius / 2).max(1);
        let offsets = [
            (-radius, 0),
            (radius, 0),
            (0, -radius),
            (0, radius),
            (-r_inner, -r_inner),
            (r_inner, -r_inner),
            (-r_inner, r_inner),
            (r_inner, r_inner),
        ];

        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                let cur = src.pixels[idx];
                let (c_rgb, c_a) = unpremul(cur);
                if c_a <= 1e-6 {
                    continue;
                }

                let mut sr = [0.0f32; 8];
                let mut sg = [0.0f32; 8];
                let mut sb = [0.0f32; 8];
                let mut sl = [0.0f32; 8];

                for (k, &(ox, oy)) in offsets.iter().enumerate() {
                    let sx = (x as isize + ox).clamp(0, w as isize - 1) as usize;
                    let sy = (y as isize + oy).clamp(0, h as isize - 1) as usize;
                    let (n_rgb, _) = unpremul(src.pixels[sy * w + sx]);
                    sr[k] = n_rgb[0];
                    sg[k] = n_rgb[1];
                    sb[k] = n_rgb[2];
                    sl[k] = luma(n_rgb);
                }

                // Order-statistic trimmed median of 8 taps via partial insertion sort indices
                let mut ord = [0usize, 1, 2, 3, 4, 5, 6, 7];
                for i in 1..8 {
                    let mut j = i;
                    while j > 0 && sl[ord[j - 1]] > sl[ord[j]] {
                        ord.swap(j - 1, j);
                        j -= 1;
                    }
                }
                let m1 = ord[3];
                let m2 = ord[4];
                let med = [
                    0.5 * (sr[m1] + sr[m2]),
                    0.5 * (sg[m1] + sg[m2]),
                    0.5 * (sb[m1] + sb[m2]),
                ];
                // Local dispersion (IQR) prevents wiping crisp genuine scene edges
                let iqr = (sl[ord[5]] - sl[ord[2]]).abs();
                let diff = ((c_rgb[0] - med[0]).abs())
                    .max((c_rgb[1] - med[1]).abs())
                    .max((c_rgb[2] - med[2]).abs());

                let effective_thresh = threshold + iqr * detail_protect * 0.65;
                if diff > effective_thresh {
                    let w_rep = ((diff - effective_thresh) / (effective_thresh.max(0.02) + 0.08)).clamp(0.0, 1.0);
                    let rep = [
                        c_rgb[0] + (med[0] - c_rgb[0]) * w_rep,
                        c_rgb[1] + (med[1] - c_rgb[1]) * w_rep,
                        c_rgb[2] + (med[2] - c_rgb[2]) * w_rep,
                    ];
                    pixels[idx] = mix_premul(cur, premul(rep, c_a), mix);
                }
            }
        }

        ctx.pool.release(src);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 3. VAMPIRE Light Flicker (ABI 2)
// ---------------------------------------------------------------------------

pub struct LightFlicker;

static LIGHT_FLICKER_PARAMS: &[ParamDef] = &[
    ParamDef::popup("waveform", "Waveform", FLICKER_WAVES, 0),
    ParamDef::slider("amplitude", "Flicker Amplitude", 0.35, 0.0, 1.5, 0.0, 1.0, 2),
    ParamDef::slider("frequency", "Speed (Hz)", 12.0, 0.5, 60.0, 1.0, 35.0, 1),
    ParamDef::slider("color_jitter", "Color Temp Jitter", 0.18, 0.0, 1.0, 0.0, 0.7, 2),
    ParamDef::slider("bias", "Exposure Bias (EV)", 0.0, -2.0, 2.0, -1.0, 1.0, 2),
    ParamDef::slider("seed", "Seed", 404.0, 0.0, 10000.0, 0.0, 2000.0, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static LIGHT_FLICKER_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.cinematic.light_flicker",
    name: "VAMPIRE Light Flicker",
    category: CAT_CINEMATIC,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Time-varying exposure and color temperature flicker simulating firelight, fluorescent tubes, and camera strobes.",
    abi_version: 2,
    params: LIGHT_FLICKER_PARAMS,
};

impl VampireEffect for LightFlicker {
    fn manifest(&self) -> &'static EffectManifest {
        &LIGHT_FLICKER_MANIFEST
    }

    fn render(
        &self,
        ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let waveform = r.index(0);
        let amp = r.f32_clamped(0.35, 0.0, 2.5);
        let freq = r.f32_clamped(12.0, 0.1, 120.0);
        let color_jitter = r.f32_clamped(0.18, 0.0, 1.0);
        let bias = r.f32_clamped(0.0, -4.0, 4.0);
        let seed = r.f32_clamped(404.0, 0.0, 100000.0) as u32;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        let enabled = r.bool(true);

        if !enabled || mix <= 1e-4 {
            return Ok(());
        }

        let t = (ctx.frame.time as f32) * freq;
        let wave = match waveform {
            1 => {
                // Fluorescent hum: 50/60Hz harmonic + random starter dip
                let s = (t * std::f32::consts::TAU).sin() * 0.5
                    + (t * 2.0 * std::f32::consts::TAU).cos() * 0.25;
                let dip = value_noise_2d(t * 0.65, 2.0, seed);
                s - if dip < 0.22 { 0.8 } else { 0.0 }
            }
            2 => {
                // Strobe spike bursts
                let n = value_noise_2d(t * 1.4, 9.0, seed);
                if n > 0.72 { (n - 0.72) * 3.5 } else { -0.25 }
            }
            _ => {
                // Organic multi-octave flicker
                (value_noise_2d(t, 1.0, seed) - 0.5) * 1.6
                    + (value_noise_2d(t * 2.3, 5.0, seed ^ 17) - 0.5) * 0.6
            }
        };

        let ev = bias + wave * amp;
        let gain = 2.0f32.powf(ev).clamp(0.05, 8.0);
        let c_shift = (value_noise_2d(t * 0.85, 13.0, seed ^ 77) - 0.5) * 2.0 * color_jitter;
        let gain_rgb = [
            gain * (1.0 + c_shift * 0.35),
            gain,
            gain * (1.0 - c_shift * 0.35),
        ];

        for p in pixels.iter_mut() {
            let (rgb, a) = unpremul(*p);
            if a <= 1e-6 {
                continue;
            }
            let lin = srgb_to_linear(rgb);
            let out = linear_to_srgb([
                lin[0] * gain_rgb[0],
                lin[1] * gain_rgb[1],
                lin[2] * gain_rgb[2],
            ]);
            *p = mix_premul(*p, premul(out, a), mix);
        }

        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 4. VAMPIRE Cinematic Vignette (ABI 1)
// ---------------------------------------------------------------------------

pub struct CinematicVignette;

static VIGNETTE_PARAMS: &[ParamDef] = &[
    ParamDef::slider("amount", "Amount", 42.0, -100.0, 100.0, -50.0, 100.0, 1),
    ParamDef::slider("radius", "Radius", 0.78, 0.1, 2.0, 0.2, 1.5, 2),
    ParamDef::slider("softness", "Softness", 0.55, 0.05, 1.5, 0.05, 1.2, 2),
    ParamDef::slider("roundness", "Roundness", 0.75, 0.0, 1.0, 0.0, 1.0, 2),
    ParamDef::point("center", "Center", [0.5, 0.5]),
    ParamDef::color("tint", "Vignette Color", [0.02, 0.01, 0.04, 1.0]),
    ParamDef::popup("mode", "Blend Mode", VIGNETTE_MODES, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static VIGNETTE_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.cinematic.vignette",
    name: "VAMPIRE Cinematic Vignette",
    category: CAT_CINEMATIC,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Superellipse optical lens falloff with anamorphic roundness, feather softness, and tinted shadows.",
    abi_version: 1,
    params: VIGNETTE_PARAMS,
};

impl VampireEffect for CinematicVignette {
    fn manifest(&self) -> &'static EffectManifest {
        &VIGNETTE_MANIFEST
    }

    fn render(
        &self,
        ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let amount = r.f32_clamped(42.0, -100.0, 100.0) / 100.0;
        let radius = r.f32_clamped(0.78, 0.05, 3.0);
        let softness = r.f32_clamped(0.55, 0.02, 2.0);
        let roundness = r.f32_clamped(0.75, 0.0, 1.0);
        let center = r.point([ctx.frame.width as f32 * 0.5, ctx.frame.height as f32 * 0.5]);
        let tint = r.color([0.02, 0.01, 0.04, 1.0]);
        let mode = r.index(0);
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        let enabled = r.bool(true);

        if !enabled || mix <= 1e-4 || amount.abs() <= 1e-4 {
            return Ok(());
        }

        let w = ctx.frame.width;
        let h = ctx.frame.height;
        let wf = w.max(1) as f32;
        let hf = h.max(1) as f32;
        let tint_lin = srgb_to_linear([tint[0], tint[1], tint[2]]);
        let exp_p = 2.0 + (1.0 - roundness) * 5.0;

        for y in 0..h {
            let dy = ((y as f32 - center[1]) / (0.5 * hf)).abs();
            for x in 0..w {
                let dx = ((x as f32 - center[0]) / (0.5 * wf)).abs();
                let d = (dx.powf(exp_p) + dy.powf(exp_p)).powf(1.0 / exp_p);

                let t = ((d - radius) / softness.max(0.02)).clamp(0.0, 1.0);
                let falloff = t * t * (3.0 - 2.0 * t);

                let idx = y * w + x;
                let (rgb, a) = unpremul(pixels[idx]);
                if a <= 1e-6 {
                    continue;
                }
                let lin = srgb_to_linear(rgb);
                let strength = (falloff * amount.abs() * mix).clamp(0.0, 1.0);

                let out_lin = if amount >= 0.0 {
                    match mode {
                        1 => {
                            let f = 1.0 - strength;
                            [
                                lin[0] * (f + tint_lin[0] * strength),
                                lin[1] * (f + tint_lin[1] * strength),
                                lin[2] * (f + tint_lin[2] * strength),
                            ]
                        }
                        2 => [
                            lin[0] * (1.0 - 0.85 * strength) + tint_lin[0] * strength * 0.25,
                            lin[1] * (1.0 - 0.85 * strength) + tint_lin[1] * strength * 0.25,
                            lin[2] * (1.0 - 0.85 * strength) + tint_lin[2] * strength * 0.25,
                        ],
                        _ => [
                            lin[0] + (tint_lin[0] - lin[0]) * strength,
                            lin[1] + (tint_lin[1] - lin[1]) * strength,
                            lin[2] + (tint_lin[2] - lin[2]) * strength,
                        ],
                    }
                } else {
                    [
                        lin[0] + strength * (0.65 + tint_lin[0]),
                        lin[1] + strength * (0.65 + tint_lin[1]),
                        lin[2] + strength * (0.65 + tint_lin[2]),
                    ]
                };

                pixels[idx] = premul(linear_to_srgb(out_lin), a);
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 5. VAMPIRE Film Gate (ABI 1)
// ---------------------------------------------------------------------------

pub struct FilmGate;

static FILM_GATE_PARAMS: &[ParamDef] = &[
    ParamDef::popup("aspect_preset", "Gate Aspect Preset", GATE_RATIOS, 0),
    ParamDef::slider("custom_ratio", "Custom Aspect Ratio", 2.39, 1.0, 4.0, 1.2, 3.0, 2),
    ParamDef::slider("corner_radius", "Gate Corner Radius (px)", 14.0, 0.0, 160.0, 0.0, 80.0, 1),
    ParamDef::slider("feather", "Gate Edge Softness (px)", 2.5, 0.5, 40.0, 0.5, 16.0, 1),
    ParamDef::slider("offset_y", "Vertical Pan (%)", 0.0, -50.0, 50.0, -30.0, 30.0, 1),
    ParamDef::color("matte_color", "Matte Color", [0.0, 0.0, 0.0, 1.0]),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static FILM_GATE_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.cinematic.film_gate",
    name: "VAMPIRE Film Gate",
    category: CAT_CINEMATIC,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Cinema aperture letterbox and rounded gate frame mask with smooth subpixel feathering.",
    abi_version: 1,
    params: FILM_GATE_PARAMS,
};

impl VampireEffect for FilmGate {
    fn manifest(&self) -> &'static EffectManifest {
        &FILM_GATE_MANIFEST
    }

    fn render(
        &self,
        ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let preset = r.index(0);
        let custom_ratio = r.f32_clamped(2.39, 0.5, 5.0);
        let corner_r = ctx.frame.px(r.f32_clamped(14.0, 0.0, 300.0));
        let feather = ctx.frame.px(r.f32_clamped(2.5, 0.5, 80.0)).max(0.5);
        let offset_y = r.f32_clamped(0.0, -50.0, 50.0) / 100.0;
        let matte = r.color([0.0, 0.0, 0.0, 1.0]);
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        let enabled = r.bool(true);

        if !enabled || mix <= 1e-4 {
            return Ok(());
        }

        let target_ratio = match preset {
            0 => 2.39,
            1 => 2.00,
            2 => 1.85,
            3 => 1.3333,
            _ => custom_ratio,
        };

        let w = ctx.frame.width;
        let h = ctx.frame.height;
        let wf = w as f32;
        let hf = h as f32;
        let src_ratio = wf / hf.max(1.0);

        let (half_w, half_h) = if target_ratio >= src_ratio {
            (0.5 * wf, (0.5 * wf / target_ratio).min(0.5 * hf))
        } else {
            ((0.5 * hf * target_ratio).min(0.5 * wf), 0.5 * hf)
        };
        let cx = 0.5 * wf;
        let cy = 0.5 * hf * (1.0 + offset_y);
        let rad = corner_r.min(half_w * 0.45).min(half_h * 0.45);
        let matte_px = premul([matte[0], matte[1], matte[2]], matte[3]);

        for y in 0..h {
            let py = (y as f32 - cy).abs();
            for x in 0..w {
                let px = (x as f32 - cx).abs();
                let qx = px - (half_w - rad);
                let qy = py - (half_h - rad);
                let sdf = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rad;
                let mask = ((-sdf) / feather + 0.5).clamp(0.0, 1.0);
                let smooth_mask = mask * mask * (3.0 - 2.0 * mask);

                let idx = y * w + x;
                let src_px = pixels[idx];
                let gated = [
                    matte_px[0] + (src_px[0] - matte_px[0]) * smooth_mask,
                    matte_px[1] + (src_px[1] - matte_px[1]) * smooth_mask,
                    matte_px[2] + (src_px[2] - matte_px[2]) * smooth_mask,
                    matte_px[3] + (src_px[3] - matte_px[3]) * smooth_mask,
                ];
                pixels[idx] = mix_premul(src_px, gated, mix);
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 6. VAMPIRE Exposure (ABI 1)
// ---------------------------------------------------------------------------

pub struct Exposure;

static EXPOSURE_PARAMS: &[ParamDef] = &[
    ParamDef::slider("exposure_ev", "Exposure (EV Stops)", 0.25, -6.0, 6.0, -3.0, 3.0, 2),
    ParamDef::slider("contrast", "Contrast", 1.08, 0.2, 2.5, 0.5, 1.8, 2),
    ParamDef::slider("saturation", "Saturation", 1.0, 0.0, 2.5, 0.0, 2.0, 2),
    ParamDef::slider("temperature", "Color Temp", 0.0, -1.0, 1.0, -1.0, 1.0, 2),
    ParamDef::slider("tint", "Green / Magenta Tint", 0.0, -1.0, 1.0, -1.0, 1.0, 2),
    ParamDef::slider("shoulder", "Highlight Rolloff", 0.35, 0.0, 1.0, 0.0, 1.0, 2),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static EXPOSURE_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.cinematic.exposure",
    name: "VAMPIRE Exposure",
    category: CAT_CINEMATIC,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Photometric linear-light exposure stop control with filmic contrast pivot, white balance temperature, and highlight rolloff.",
    abi_version: 1,
    params: EXPOSURE_PARAMS,
};

impl VampireEffect for Exposure {
    fn manifest(&self) -> &'static EffectManifest {
        &EXPOSURE_MANIFEST
    }

    fn render(
        &self,
        _ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let ev = r.f32_clamped(0.25, -8.0, 8.0);
        let contrast = r.f32_clamped(1.08, 0.1, 3.0);
        let saturation = r.f32_clamped(1.0, 0.0, 3.0);
        let temp = r.f32_clamped(0.0, -1.0, 1.0);
        let tint = r.f32_clamped(0.0, -1.0, 1.0);
        let shoulder = r.f32_clamped(0.35, 0.0, 1.0);
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        let enabled = r.bool(true);

        if !enabled || mix <= 1e-4 {
            return Ok(());
        }

        let gain = 2.0f32.powf(ev);
        let wb = [
            1.0 + temp * 0.28 + tint * 0.12,
            1.0 - tint * 0.18,
            1.0 - temp * 0.28 + tint * 0.12,
        ];
        const PIVOT: f32 = 0.18;

        for p in pixels.iter_mut() {
            let cur = *p;
            let (rgb, a) = unpremul(cur);
            if a <= 1e-6 {
                continue;
            }
            let mut lin = srgb_to_linear(rgb);
            for c in 0..3 {
                let mut v = (lin[c] * gain * wb[c]).max(0.0);
                // Filmic linear contrast around 18% grey pivot
                v = if v > 1e-5 {
                    PIVOT * (v / PIVOT).powf(contrast)
                } else {
                    0.0
                };
                // Smooth highlight shoulder rolloff
                if shoulder > 1e-4 && v > 0.55 {
                    let excess = v - 0.55;
                    let compressed = 0.55 + excess / (1.0 + excess * shoulder * 1.4);
                    v = v + (compressed - v) * shoulder;
                }
                lin[c] = v;
            }

            if (saturation - 1.0).abs() > 1e-3 {
                let y = luma(lin);
                lin = [
                    (y + (lin[0] - y) * saturation).max(0.0),
                    (y + (lin[1] - y) * saturation).max(0.0),
                    (y + (lin[2] - y) * saturation).max(0.0),
                ];
            }

            let out = premul(linear_to_srgb(lin), a);
            *p = mix_premul(cur, out, mix);
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 7. VAMPIRE Color Bleed (ABI 1)
// ---------------------------------------------------------------------------

pub struct ColorBleed;

static COLOR_BLEED_PARAMS: &[ParamDef] = &[
    ParamDef::slider("distance", "Bleed Distance (px)", 12.0, 0.0, 80.0, 0.0, 40.0, 1),
    ParamDef::slider("chroma_shift", "Chroma Offset (px)", 2.0, -30.0, 30.0, -15.0, 15.0, 1),
    ParamDef::slider("strength", "Bleed Strength", 1.15, 0.0, 2.5, 0.0, 2.0, 2),
    ParamDef::slider("mix", "Mix", 85.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static COLOR_BLEED_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.cinematic.color_bleed",
    name: "VAMPIRE Color Bleed",
    category: CAT_CINEMATIC,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Analog chroma subsampling and lateral color smear preserving crisp luminance detail.",
    abi_version: 1,
    params: COLOR_BLEED_PARAMS,
};

impl VampireEffect for ColorBleed {
    fn manifest(&self) -> &'static EffectManifest {
        &COLOR_BLEED_MANIFEST
    }

    fn render(
        &self,
        ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let distance = ctx.frame.px(r.f32_clamped(12.0, 0.0, 160.0));
        let shift = ctx.frame.px(r.f32_clamped(2.0, -60.0, 60.0));
        let strength = r.f32_clamped(1.15, 0.0, 3.0);
        let mix = r.f32_clamped(85.0, 0.0, 100.0) / 100.0;
        let enabled = r.bool(true);

        if !enabled || mix <= 1e-4 || distance <= 0.1 {
            return Ok(());
        }

        let w = ctx.frame.width;
        let h = ctx.frame.height;
        let src = ctx.pool.acquire_copy(w, h, pixels);
        let rad = distance.clamp(1.0, 48.0).round() as isize;
        let step = (rad / 6).max(1);

        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                let base = src.pixels[idx];
                let (rgb, a) = unpremul(base);
                if a <= 1e-6 {
                    continue;
                }
                let y_orig = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];

                let mut cb_sum = 0.0f32;
                let mut cr_sum = 0.0f32;
                let mut w_sum = 0.0f32;
                let mut sx = -rad;
                while sx <= rad {
                    let wt = 1.0 - (sx.abs() as f32 / (rad as f32 + 1.0)) * 0.7;
                    let sample_x = (x as f32 + sx as f32 + shift).round().clamp(0.0, (w - 1) as f32) as usize;
                    let (nrgb, _) = unpremul(src.pixels[y * w + sample_x]);
                    let ny = 0.299 * nrgb[0] + 0.587 * nrgb[1] + 0.114 * nrgb[2];
                    cb_sum += (nrgb[2] - ny) * wt;
                    cr_sum += (nrgb[0] - ny) * wt;
                    w_sum += wt;
                    sx += step;
                }

                let inv = 1.0 / w_sum.max(1.0);
                let cb = cb_sum * inv * strength;
                let cr = cr_sum * inv * strength;
                let nr = clamp01(y_orig + cr);
                let nb = clamp01(y_orig + cb);
                let ng = clamp01((y_orig - 0.299 * nr - 0.114 * nb) / 0.587);

                pixels[idx] = mix_premul(base, premul([nr, ng, nb], a), mix);
            }
        }

        ctx.pool.release(src);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 8. VAMPIRE Atmospheric Haze (ABI 1)
// ---------------------------------------------------------------------------

pub struct AtmosphericHaze;

static ATMOS_HAZE_PARAMS: &[ParamDef] = &[
    ParamDef::slider("density", "Haze Density (%)", 36.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::color("haze_color", "Haze Color", [0.62, 0.72, 0.88, 1.0]),
    ParamDef::point("light_pos", "Sun / Scatter Source", [0.35, 0.22]),
    ParamDef::slider("scatter", "Mie Forward Scatter", 0.55, 0.0, 2.0, 0.0, 1.5, 2),
    ParamDef::slider("height_falloff", "Ground Mist Falloff", 0.45, -1.0, 1.0, -1.0, 1.0, 2),
    ParamDef::slider("wisp_noise", "Mist Wisps (%)", 28.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static ATMOS_HAZE_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.cinematic.atmospheric_haze",
    name: "VAMPIRE Atmospheric Haze",
    category: CAT_CINEMATIC,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Aerial perspective depth haze with anisotropic Mie sun scattering, ground mist gradient, and drifting atmospheric wisps.",
    abi_version: 1,
    params: ATMOS_HAZE_PARAMS,
};

impl VampireEffect for AtmosphericHaze {
    fn manifest(&self) -> &'static EffectManifest {
        &ATMOS_HAZE_MANIFEST
    }

    fn render(
        &self,
        ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let density = r.f32_clamped(36.0, 0.0, 100.0) / 100.0;
        let haze_col = r.color([0.62, 0.72, 0.88, 1.0]);
        let light_pos = r.point([ctx.frame.width as f32 * 0.35, ctx.frame.height as f32 * 0.22]);
        let scatter = r.f32_clamped(0.55, 0.0, 3.0);
        let height_falloff = r.f32_clamped(0.45, -1.0, 1.0);
        let wisp_noise = r.f32_clamped(28.0, 0.0, 100.0) / 100.0;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        let enabled = r.bool(true);

        if !enabled || mix <= 1e-4 || density <= 1e-4 {
            return Ok(());
        }

        let w = ctx.frame.width;
        let h = ctx.frame.height;
        let wf = w.max(1) as f32;
        let hf = h.max(1) as f32;
        let norm_d = wf.hypot(hf).max(1.0);
        let haze_lin = srgb_to_linear([haze_col[0], haze_col[1], haze_col[2]]);
        let t_drift = (ctx.frame.time as f32) * 0.25;

        for y in 0..h {
            let v = y as f32 / hf;
            // Ground mist gradient: positive = thicker near bottom, negative = thicker at sky/top
            let h_mod = if height_falloff >= 0.0 {
                (1.0 - height_falloff * 0.6) + height_falloff * v
            } else {
                (1.0 + height_falloff * 0.6) + (-height_falloff) * (1.0 - v)
            };

            for x in 0..w {
                let idx = y * w + x;
                let cur = pixels[idx];
                let (rgb, a) = unpremul(cur);
                if a <= 1e-6 {
                    continue;
                }
                let lin = srgb_to_linear(rgb);

                // Mie forward-scattering lobe toward light_pos
                let dx = (x as f32 - light_pos[0]) / norm_d;
                let dy = (y as f32 - light_pos[1]) / norm_d;
                let dist = dx.hypot(dy);
                let mie = (-dist * 2.8).exp() * scatter;

                // Subtle FBM wisp variation
                let wisp = if wisp_noise > 1e-4 {
                    let n = fbm_3d(x as f32 / wf * 3.5 + t_drift, y as f32 / hf * 3.5, t_drift * 0.5, 3, 701);
                    1.0 + (n - 0.5) * 0.9 * wisp_noise
                } else {
                    1.0
                };

                let fog_t = (density * h_mod * wisp * 0.78).clamp(0.0, 0.96);
                let sun_tint = [
                    haze_lin[0] * (1.0 + mie * 1.15),
                    haze_lin[1] * (1.0 + mie * 1.05),
                    haze_lin[2] * (1.0 + mie * 0.85),
                ];

                let out_lin = [
                    lin[0] + (sun_tint[0] - lin[0]) * fog_t,
                    lin[1] + (sun_tint[1] - lin[1]) * fog_t,
                    lin[2] + (sun_tint[2] - lin[2]) * fog_t,
                ];
                let out = premul(linear_to_srgb(out_lin), a);
                pixels[idx] = mix_premul(cur, out, mix);
            }
        }

        Ok(())
    }
}
