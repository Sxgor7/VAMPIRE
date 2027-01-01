//! Category D: Stylization effects (10 complete effects).

use crate::{EDGE_MODE_OPTIONS, EffectRenderCtx, VampireEffect};
use std::f32::consts::PI;
use vampire_core::color::{adjust_saturation, luma, premul, unpremul};
use vampire_core::filter::{fast_gaussian_blur, sobel_grad};
use vampire_core::noise::{hash2, hash3, value_noise_2d};
use vampire_core::{EdgeMode, FrameSlice};
use vampire_params::{EffectManifest, FlatReader, ParamDef};

const CAT_STYLIZE: &str = "VAMPIRE Stylization";
const HALFTONE_MODES: &[&str] = &["Monochrome", "CMYK Print", "RGB Phosphor", "Duotone"];
const POSTER_MODES: &[&str] = &["RGB Channels", "Luminance"];
const EDGE_MODES: &[&str] = &["White on Black", "Colored Edges", "Neon Glow Edges", "Overlay Ink"];

pub fn register(out: &mut Vec<Box<dyn VampireEffect>>) {
    out.push(Box::new(FilmGrain));
    out.push(Box::new(Vhs));
    out.push(Box::new(RgbSplit));
    out.push(Box::new(Glitch));
    out.push(Box::new(Scanlines));
    out.push(Box::new(Halftone));
    out.push(Box::new(Posterization));
    out.push(Box::new(EdgeDetection));
    out.push(Box::new(Sketch));
    out.push(Box::new(Cartoon));
}

#[inline]
fn mix_premul(a: [f32; 4], b: [f32; 4], mix: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * mix,
        a[1] + (b[1] - a[1]) * mix,
        a[2] + (b[2] - a[2]) * mix,
        a[3] + (b[3] - a[3]) * mix,
    ]
}

// ---------------------------------------------------------------------------
// 1. VAMPIRE Film Grain
// ---------------------------------------------------------------------------

pub struct FilmGrain;

static FILM_GRAIN_PARAMS: &[ParamDef] = &[
    ParamDef::slider("amount", "Grain Amount", 32.0, 0.0, 100.0, 0.0, 80.0, 1),
    ParamDef::slider("size", "Grain Size", 1.35, 0.5, 5.0, 0.8, 3.5, 2),
    ParamDef::slider("shadow_weight", "Shadows Weight", 0.45, 0.0, 2.0, 0.0, 1.5, 2),
    ParamDef::slider("highlight_weight", "Highlights Weight", 0.25, 0.0, 2.0, 0.0, 1.5, 2),
    ParamDef::checkbox("monochrome", "Monochrome Grain", false),
    ParamDef::slider("fps", "Grain FPS", 24.0, 0.0, 60.0, 0.0, 30.0, 0),
    ParamDef::slider("seed", "Seed", 404.0, 0.0, 10000.0, 0.0, 2000.0, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static FILM_GRAIN_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.stylize.film_grain",
    name: "VAMPIRE Film Grain",
    category: CAT_STYLIZE,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Luminance-weighted organic film emulsion grain with independent shadow/highlight response and grain clump sizing.",
    abi_version: 1,
    params: FILM_GRAIN_PARAMS,
};

impl VampireEffect for FilmGrain {
    fn manifest(&self) -> &'static EffectManifest { &FILM_GRAIN_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let amt = r.f32_clamped(32.0, 0.0, 150.0) / 100.0 * 0.26;
        let size = (r.f32_clamped(1.35, 0.5, 6.0) * ctx.frame.scale).max(0.5);
        let sh_w = r.f32_clamped(0.45, 0.0, 2.5);
        let hi_w = r.f32_clamped(0.25, 0.0, 2.5);
        let mono = r.bool(false);
        let fps = r.f32_clamped(24.0, 0.0, 120.0);
        let seed_base = r.f32_clamped(404.0, 0.0, 100000.0).round() as u32;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || amt <= 1e-5 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let fstep = if fps > 0.1 { (ctx.frame.time as f32 * fps).floor() as i32 } else { 0 };
        let inv_sz = 1.0 / size;

        for y in 0..h {
            let gy = y as f32 * inv_sz;
            for x in 0..w {
                let gx = x as f32 * inv_sz;
                let idx = y * w + x;
                let (rgb, a) = unpremul(pixels[idx]);
                if a <= 1e-6 { continue; }
                let y_val = luma(rgb).clamp(0.0, 1.0);
                // Bell-shaped midtone grain curve + user shadow/highlight weights
                let bell = 4.0 * y_val * (1.0 - y_val);
                let l_weight = bell + (1.0 - y_val) * (1.0 - y_val) * sh_w + y_val * y_val * hi_w;
                let amp = amt * l_weight * mix;

                let n0 = (value_noise_2d(gx, gy, seed_base.wrapping_add(fstep as u32 * 97))
                    + value_noise_2d(gx * 2.1, gy * 2.1, seed_base.wrapping_add(fstep as u32 * 131 + 17)) * 0.5)
                    / 1.5 - 0.5;
                let (nr, ng, nb) = if mono {
                    (n0, n0, n0)
                } else {
                    let n_r = value_noise_2d(gx + 3.1, gy + 1.7, seed_base.wrapping_add(fstep as u32 * 193)) - 0.5;
                    let n_b = value_noise_2d(gx + 9.4, gy + 5.2, seed_base.wrapping_add(fstep as u32 * 251)) - 0.5;
                    (n0 * 0.6 + n_r * 0.65, n0, n0 * 0.6 + n_b * 0.75)
                };
                pixels[idx] = premul(
                    [
                        (rgb[0] + nr * amp).max(0.0),
                        (rgb[1] + ng * amp).max(0.0),
                        (rgb[2] + nb * amp).max(0.0),
                    ],
                    a,
                );
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 2. VAMPIRE VHS (ABI 2)
// ---------------------------------------------------------------------------

pub struct Vhs;

static VHS_PARAMS: &[ParamDef] = &[
    ParamDef::slider("tracking_error", "Tracking Jitter", 45.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("tape_noise", "Tape Snow & Streaks", 35.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("chroma_bleed", "Chroma Smear", 55.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("scanlines", "Scanlines", 45.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("head_switch", "Head-Switching Bar", 65.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("speed", "Tape Flutter Speed", 12.0, 0.0, 60.0, 0.0, 30.0, 1),
    ParamDef::slider("seed", "Seed", 1994.0, 0.0, 10000.0, 0.0, 3000.0, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static VHS_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.stylize.vhs",
    name: "VAMPIRE VHS",
    category: CAT_STYLIZE,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Analog magnetic tape emulation featuring YIQ horizontal chroma smear, tracking jitter, bottom head-switching distortion, and dropout snow.",
    abi_version: 2,
    params: VHS_PARAMS,
};

impl VampireEffect for Vhs {
    fn manifest(&self) -> &'static EffectManifest { &VHS_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let jitter = r.f32_clamped(45.0, 0.0, 100.0) / 100.0;
        let noise_amt = r.f32_clamped(35.0, 0.0, 100.0) / 100.0;
        let chroma_smear = r.f32_clamped(55.0, 0.0, 100.0) / 100.0;
        let scanlines = r.f32_clamped(45.0, 0.0, 100.0) / 100.0;
        let head_sw = r.f32_clamped(65.0, 0.0, 100.0) / 100.0;
        let speed = r.f32_clamped(12.0, 0.0, 60.0);
        let seed_base = r.f32_clamped(1994.0, 0.0, 100000.0).round() as u32;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let wf = w as f32;
        let hf = h as f32;
        let mut src_copy = ctx.pool.acquire(w, h);
        src_copy.pixels[..w*h].copy_from_slice(&pixels[..w*h]);
        let src_view = FrameSlice::new(w, h, &src_copy.pixels);
        let frame_i = (ctx.frame.time as f32 * speed.max(0.1)).floor() as i32;
        let seed = seed_base.wrapping_add(frame_i as u32 * 317);
        let chroma_off = ctx.frame.px(7.5 * chroma_smear + 1.5);

        for y in 0..h {
            let ny = y as f32 / hf.max(1.0);
            // Head-switching shear in bottom 7% of frame
            let bottom_t = ((ny - 0.93) / 0.07).clamp(0.0, 1.0);
            let sw_shift = bottom_t * bottom_t * head_sw * wf * 0.06
                * ((ny * 95.0 + frame_i as f32 * 2.1).sin());
            let row_jit = (hash2(y as i32 / 2, frame_i, seed) * 2.0 - 1.0)
                * jitter * ctx.frame.px(4.5)
                + if hash2(y as i32 / 8, 77, seed) > 0.975 { jitter * ctx.frame.px(24.0) } else { 0.0 };
            let scan_mul = 1.0 - scanlines * 0.28 * (0.5 + 0.5 * (y as f32 * 1.57).sin());
            let dropout_line = hash2(y as i32, 91, seed) > (1.0 - 0.015 * noise_amt);

            for x in 0..w {
                let sx = x as f32 + sw_shift + row_jit;
                let sy = y as f32;
                let p_luma = src_view.sample_bilinear(sx, sy, EdgeMode::Clamp);
                let p_c1 = src_view.sample_bilinear(sx - chroma_off, sy, EdgeMode::Clamp);
                let p_c2 = src_view.sample_bilinear(sx + chroma_off, sy, EdgeMode::Clamp);

                let (rgb_l, a) = unpremul(p_luma);
                let (rgb_c1, _) = unpremul(p_c1);
                let (rgb_c2, _) = unpremul(p_c2);
                let y_ch = luma(rgb_l);
                // Extract smoothed chroma from offset samples and recombine with sharp Y
                let c_avg = [
                    0.5 * (rgb_c1[0] + rgb_c2[0]),
                    0.5 * (rgb_c1[1] + rgb_c2[1]),
                    0.5 * (rgb_c1[2] + rgb_c2[2]),
                ];
                let yc = luma(c_avg);
                let mut rgb = [
                    (y_ch + (c_avg[0] - yc) * (0.65 + 0.65 * chroma_smear)) * scan_mul,
                    (y_ch + (c_avg[1] - yc) * (0.65 + 0.65 * chroma_smear)) * scan_mul,
                    (y_ch + (c_avg[2] - yc) * (0.65 + 0.65 * chroma_smear)) * scan_mul,
                ];

                // Tape snow + horizontal white dropout streaks
                let snow = (hash3(x as i32 / 2, y as i32, frame_i, seed) - 0.5) * 0.22 * noise_amt;
                rgb[0] += snow; rgb[1] += snow; rgb[2] += snow;
                if dropout_line && hash2(x as i32 / 14, y as i32, seed.wrapping_add(13)) > 0.65 {
                    let streak = 0.45 * noise_amt;
                    rgb[0] += streak; rgb[1] += streak; rgb[2] += streak;
                }
                if let Some(prev) = ctx.prev {
                    let (prgb, _) = unpremul(prev.pixels[y * w + x]);
                    let ghost = 0.14 * chroma_smear;
                    rgb[0] = rgb[0] * (1.0 - ghost) + prgb[0] * ghost;
                    rgb[1] = rgb[1] * (1.0 - ghost) + prgb[1] * ghost;
                    rgb[2] = rgb[2] * (1.0 - ghost) + prgb[2] * ghost;
                }

                let vhs_px = premul([rgb[0].max(0.0), rgb[1].max(0.0), rgb[2].max(0.0)], a);
                pixels[y * w + x] = mix_premul(pixels[y * w + x], vhs_px, mix);
            }
        }
        ctx.pool.release(src_copy);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 3. VAMPIRE RGB Split
// ---------------------------------------------------------------------------

pub struct RgbSplit;

static RGB_SPLIT_PARAMS: &[ParamDef] = &[
    ParamDef::slider("amount", "Split Distance", 12.0, 0.0, 200.0, 0.0, 80.0, 1),
    ParamDef::angle("angle", "Angle", 0.0),
    ParamDef::slider("red_scale", "Red Offset Scale", 1.0, -2.0, 2.0, -1.5, 1.5, 2),
    ParamDef::slider("green_scale", "Green Offset Scale", 0.0, -2.0, 2.0, -1.5, 1.5, 2),
    ParamDef::slider("blue_scale", "Blue Offset Scale", -1.0, -2.0, 2.0, -1.5, 1.5, 2),
    ParamDef::popup("edge_mode", "Edge Mode", EDGE_MODE_OPTIONS, 2),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static RGB_SPLIT_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.stylize.rgb_split",
    name: "VAMPIRE RGB Split",
    category: CAT_STYLIZE,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Directional per-channel R/G/B offset separation for energetic stylized splits.",
    abi_version: 1,
    params: RGB_SPLIT_PARAMS,
};

impl VampireEffect for RgbSplit {
    fn manifest(&self) -> &'static EffectManifest { &RGB_SPLIT_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let amt = ctx.frame.px(r.f32_clamped(12.0, 0.0, 400.0));
        let ang = r.f32(0.0) * PI / 180.0;
        let rs = r.f32_clamped(1.0, -3.0, 3.0);
        let gs = r.f32_clamped(0.0, -3.0, 3.0);
        let bs = r.f32_clamped(-1.0, -3.0, 3.0);
        let edge = EdgeMode::from_index(r.index(2));
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_copy = ctx.pool.acquire(w, h);
        src_copy.pixels[..w*h].copy_from_slice(&pixels[..w*h]);
        let src_view = FrameSlice::new(w, h, &src_copy.pixels);
        let (sa, ca) = ang.sin_cos();

        for y in 0..h {
            let fy = y as f32;
            for x in 0..w {
                let fx = x as f32;
                let pr = src_view.sample_bilinear(fx + ca * amt * rs, fy + sa * amt * rs, edge);
                let pg = src_view.sample_bilinear(fx + ca * amt * gs, fy + sa * amt * gs, edge);
                let pb = src_view.sample_bilinear(fx + ca * amt * bs, fy + sa * amt * bs, edge);
                let (rr, ar) = unpremul(pr);
                let (gg, ag) = unpremul(pg);
                let (bb, ab) = unpremul(pb);
                let out = premul([rr[0], gg[1], bb[2]], (ar + ag + ab) / 3.0);
                pixels[y * w + x] = mix_premul(pixels[y * w + x], out, mix);
            }
        }
        ctx.pool.release(src_copy);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 4. VAMPIRE Glitch (ABI 2)
// ---------------------------------------------------------------------------

pub struct Glitch;

static GLITCH_PARAMS: &[ParamDef] = &[
    ParamDef::slider("intensity", "Intensity", 45.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("block_size", "Block Size", 24.0, 4.0, 160.0, 8.0, 96.0, 0),
    ParamDef::slider("slice_tears", "Slice Tears", 55.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("rgb_shift", "RGB Shift", 45.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("color_corrupt", "Color Corruption", 25.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("temporal_stutter", "Temporal Stutter", 35.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("speed", "Animation Speed", 6.0, 0.0, 30.0, 0.0, 15.0, 1),
    ParamDef::slider("seed", "Random Seed", 1337.0, 0.0, 10000.0, 0.0, 5000.0, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static GLITCH_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.stylize.glitch",
    name: "VAMPIRE Glitch",
    category: CAT_STYLIZE,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Digital signal glitch with horizontal scanline tears, macroblock displacement, RGB channel split, color bit-crush, and temporal stutter.",
    abi_version: 2,
    params: GLITCH_PARAMS,
};

impl VampireEffect for Glitch {
    fn manifest(&self) -> &'static EffectManifest { &GLITCH_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let intensity = r.f32_clamped(45.0, 0.0, 100.0) / 100.0;
        let block_px = ctx.frame.px(r.f32_clamped(24.0, 4.0, 256.0)).max(2.0);
        let slice_tears = r.f32_clamped(55.0, 0.0, 100.0) / 100.0;
        let rgb_shift = r.f32_clamped(45.0, 0.0, 100.0) / 100.0;
        let corrupt = r.f32_clamped(25.0, 0.0, 100.0) / 100.0;
        let stutter = r.f32_clamped(35.0, 0.0, 100.0) / 100.0;
        let speed = r.f32_clamped(6.0, 0.0, 60.0);
        let seed_base = r.f32_clamped(1337.0, 0.0, 100000.0).round() as u32;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || intensity <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_copy = ctx.pool.acquire(w, h);
        src_copy.pixels[..w*h].copy_from_slice(&pixels[..w*h]);
        let src_view = FrameSlice::new(w, h, &src_copy.pixels);
        let wf = w as f32;
        let step_t = (ctx.frame.time as f32 * speed.max(0.01)).floor() as u32;
        let seed = seed_base.wrapping_add(step_t.wrapping_mul(193));

        for y in 0..h {
            let band_y = (y as f32 / (block_px * 0.45)).floor() as i32;
            let fine_y = (y as f32 / 3.0).floor() as i32;
            let tear_active = hash2(band_y, 17, seed) > (1.0 - 0.35 * intensity * slice_tears);
            let tear_dx = if tear_active {
                (hash2(band_y, 91, seed) * 2.0 - 1.0) * wf * 0.14 * intensity * slice_tears
            } else if hash2(fine_y, 53, seed) > (1.0 - 0.12 * intensity * slice_tears) {
                (hash2(fine_y, 131, seed) * 2.0 - 1.0) * wf * 0.04 * intensity
            } else { 0.0 };
            let chroma_dx = (1.5 + wf * 0.028 * intensity) * rgb_shift * if tear_active { 1.8 } else { 0.45 };

            for x in 0..w {
                let bx = (x as f32 / block_px).floor() as i32;
                let by = (y as f32 / block_px).floor() as i32;
                let block_active = hash2(bx, by, seed.wrapping_add(7)) > (1.0 - 0.25 * intensity);
                let mut dx = tear_dx;
                let mut dy = 0.0f32;
                if block_active {
                    dx += (hash2(bx, by, seed.wrapping_add(11)) * 2.0 - 1.0) * block_px * 1.8 * intensity;
                    dy += (hash2(bx, by, seed.wrapping_add(23)) * 2.0 - 1.0) * block_px * 0.55 * intensity;
                }
                let active_view = if block_active && stutter > 0.05 && hash2(bx, by, seed.wrapping_add(41)) < stutter {
                    ctx.prev.unwrap_or(src_view)
                } else { src_view };
                let (sx, sy) = (x as f32 + dx, y as f32 + dy);
                let (rr, ar) = unpremul(active_view.sample_bilinear(sx - chroma_dx, sy, EdgeMode::Repeat));
                let (gg, ag) = unpremul(active_view.sample_bilinear(sx, sy, EdgeMode::Repeat));
                let (bb, ab) = unpremul(active_view.sample_bilinear(sx + chroma_dx, sy, EdgeMode::Repeat));
                let mut out_rgb = [rr[0], gg[1], bb[2]];
                if corrupt > 1e-3 && (block_active || tear_active) && hash2(bx * 3, band_y, seed.wrapping_add(71)) < corrupt * 0.65 {
                    out_rgb = [out_rgb[2] * 1.15, (out_rgb[0] * 4.0).round() / 4.0, out_rgb[1] * 1.1];
                }
                pixels[y * w + x] = mix_premul(pixels[y * w + x], premul(out_rgb, (ar + ag + ab) / 3.0), mix);
            }
        }
        ctx.pool.release(src_copy);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 5. VAMPIRE Scanlines
// ---------------------------------------------------------------------------

pub struct Scanlines;

static SCANLINES_PARAMS: &[ParamDef] = &[
    ParamDef::slider("density", "Line Count", 180.0, 20.0, 1080.0, 40.0, 480.0, 0),
    ParamDef::slider("darkness", "Line Darkness (%)", 55.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("phosphor", "RGB Phosphor Grille", 35.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("scroll_speed", "Scroll Speed", 0.5, -10.0, 10.0, -4.0, 4.0, 2),
    ParamDef::slider("flicker", "CRT Flicker", 10.0, 0.0, 50.0, 0.0, 30.0, 1),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static SCANLINES_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.stylize.scanlines",
    name: "VAMPIRE Scanlines",
    category: CAT_STYLIZE,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "CRT beam scanline modulation with RGB subpixel phosphor aperture grille and subtle refresh flicker.",
    abi_version: 1,
    params: SCANLINES_PARAMS,
};

impl VampireEffect for Scanlines {
    fn manifest(&self) -> &'static EffectManifest { &SCANLINES_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let density = r.f32_clamped(180.0, 10.0, 2160.0);
        let dark = r.f32_clamped(55.0, 0.0, 100.0) / 100.0;
        let phosphor = r.f32_clamped(35.0, 0.0, 100.0) / 100.0;
        let scroll = r.f32(0.5);
        let flicker = r.f32_clamped(10.0, 0.0, 100.0) / 100.0;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let hf = h.max(1) as f32;
        let t_off = ctx.frame.time as f32 * scroll;
        let flk = 1.0 - flicker * 0.25 * (ctx.frame.time as f32 * 43.0).sin().abs();

        for y in 0..h {
            let phase = ((y as f32 / hf) * density + t_off) * std::f32::consts::TAU;
            let scan = 1.0 - dark * (0.5 + 0.5 * phase.sin());
            let row_gain = scan * flk;
            for x in 0..w {
                let idx = y * w + x;
                let (rgb, a) = unpremul(pixels[idx]);
                if a <= 1e-6 { continue; }
                let (mut rm, mut gm, mut bm) = (1.0f32, 1.0f32, 1.0f32);
                if phosphor > 1e-3 {
                    let sub = x % 3;
                    let lo = 1.0 - 0.55 * phosphor;
                    let hi = 1.0 + 0.28 * phosphor;
                    match sub {
                        0 => { rm = hi; gm = lo; bm = lo; }
                        1 => { rm = lo; gm = hi; bm = lo; }
                        _ => { rm = lo; gm = lo; bm = hi; }
                    }
                }
                let out = premul([rgb[0] * row_gain * rm, rgb[1] * row_gain * gm, rgb[2] * row_gain * bm], a);
                pixels[idx] = mix_premul(pixels[idx], out, mix);
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 6. VAMPIRE Halftone
// ---------------------------------------------------------------------------

pub struct Halftone;

static HALFTONE_PARAMS: &[ParamDef] = &[
    ParamDef::popup("mode", "Color Mode", HALFTONE_MODES, 1),
    ParamDef::slider("dot_size", "Dot Cell Size", 10.0, 3.0, 64.0, 4.0, 32.0, 1),
    ParamDef::angle("angle", "Screen Angle", 22.5),
    ParamDef::slider("contrast", "Contrast", 1.15, 0.5, 3.0, 0.7, 2.0, 2),
    ParamDef::color("ink_color", "Mono/Duo Ink Color", [0.06, 0.05, 0.08, 1.0]),
    ParamDef::color("paper_color", "Paper Color", [0.97, 0.94, 0.89, 1.0]),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static HALFTONE_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.stylize.halftone",
    name: "VAMPIRE Halftone",
    category: CAT_STYLIZE,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Anti-aliased rotated CMYK, RGB, Monochrome, and Duotone print halftone dot screen.",
    abi_version: 1,
    params: HALFTONE_PARAMS,
};

impl VampireEffect for Halftone {
    fn manifest(&self) -> &'static EffectManifest { &HALFTONE_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let mode = r.index(1);
        let cell = ctx.frame.px(r.f32_clamped(10.0, 2.5, 128.0)).max(2.5);
        let base_ang = r.f32(22.5) * PI / 180.0;
        let contrast = r.f32_clamped(1.15, 0.3, 4.0);
        let ink = r.color([0.06, 0.05, 0.08, 1.0]);
        let paper = r.color([0.97, 0.94, 0.89, 1.0]);
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let dot_sample = |x: f32, y: f32, ang: f32, val: f32| -> f32 {
            let (s, c) = ang.sin_cos();
            let u = (x * c + y * s) / cell;
            let v = (-x * s + y * c) / cell;
            let fu = u.fract().abs();
            let fv = v.fract().abs();
            let du = (if u < 0.0 { 1.0 - fu } else { fu }) - 0.5;
            let dv = (if v < 0.0 { 1.0 - fv } else { fv }) - 0.5;
            let dist = (du * du + dv * dv).sqrt();
            let adj = ((val - 0.5) * contrast + 0.5).clamp(0.0, 1.0);
            let rad = adj.sqrt() * 0.68;
            let aa = 0.09;
            1.0 - ((dist - rad) / aa + 0.5).clamp(0.0, 1.0)
        };

        for y in 0..h {
            let fy = y as f32;
            for x in 0..w {
                let fx = x as f32;
                let idx = y * w + x;
                let (rgb, a) = unpremul(pixels[idx]);
                if a <= 1e-6 { continue; }
                let out_rgb = match mode {
                    1 => {
                        // CMYK rotated angles (15, 75, 0, 45 deg offset)
                        let c = dot_sample(fx, fy, base_ang + 0.2618, 1.0 - rgb[0]);
                        let m = dot_sample(fx, fy, base_ang + 1.3090, 1.0 - rgb[1]);
                        let yk = dot_sample(fx, fy, base_ang, 1.0 - rgb[2]);
                        [(1.0 - c) * paper[0], (1.0 - m) * paper[1], (1.0 - yk) * paper[2]]
                    }
                    2 => {
                        let rd = dot_sample(fx, fy, base_ang + 0.26, rgb[0]);
                        let gd = dot_sample(fx, fy, base_ang + 1.31, rgb[1]);
                        let bd = dot_sample(fx, fy, base_ang + 0.78, rgb[2]);
                        [rd, gd, bd]
                    }
                    3 => {
                        let d = dot_sample(fx, fy, base_ang, 1.0 - luma(rgb));
                        [
                            paper[0] + (ink[0] - paper[0]) * d,
                            paper[1] + (ink[1] - paper[1]) * d,
                            paper[2] + (ink[2] - paper[2]) * d,
                        ]
                    }
                    _ => {
                        let d = dot_sample(fx, fy, base_ang, luma(rgb));
                        [d, d, d]
                    }
                };
                pixels[idx] = mix_premul(pixels[idx], premul(out_rgb, a), mix);
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 7. VAMPIRE Posterization
// ---------------------------------------------------------------------------

pub struct Posterization;

static POSTER_PARAMS: &[ParamDef] = &[
    ParamDef::slider("levels", "Levels", 5.0, 2.0, 32.0, 2.0, 16.0, 0),
    ParamDef::popup("mode", "Color Space", POSTER_MODES, 0),
    ParamDef::slider("smoothness", "Band Smoothness", 0.15, 0.0, 0.5, 0.0, 0.4, 2),
    ParamDef::color("tint", "Accent Tint", [1.0, 0.55, 0.35, 1.0]),
    ParamDef::slider("tint_mix", "Tint Mix (%)", 0.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static POSTER_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.stylize.posterization",
    name: "VAMPIRE Posterization",
    category: CAT_STYLIZE,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Clean perceptual luminance or RGB band quantization with optional smooth band edges and color tinting.",
    abi_version: 1,
    params: POSTER_PARAMS,
};

impl VampireEffect for Posterization {
    fn manifest(&self) -> &'static EffectManifest { &POSTER_MANIFEST }

    fn render(&self, _ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let levels = r.f32_clamped(5.0, 2.0, 64.0).round();
        let mode = r.index(0);
        let smooth = r.f32_clamped(0.15, 0.0, 0.5);
        let tint = r.color([1.0, 0.55, 0.35, 1.0]);
        let tint_mix = r.f32_clamped(0.0, 0.0, 100.0) / 100.0;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let quant = |v: f32| -> f32 {
            let scaled = v.clamp(0.0, 1.0) * (levels - 1.0);
            let base = scaled.floor();
            let f = scaled - base;
            let s = if smooth > 1e-3 {
                let edge = 0.5 - smooth;
                ((f - edge) / (2.0 * smooth)).clamp(0.0, 1.0)
            } else { 0.0 };
            (base + s) / (levels - 1.0)
        };

        for px in pixels.iter_mut() {
            let (rgb, a) = unpremul(*px);
            if a <= 1e-6 { continue; }
            let mut out = if mode == 1 {
                let y = luma(rgb);
                let qy = quant(y);
                let scale = if y > 1e-5 { qy / y } else { 0.0 };
                [rgb[0] * scale, rgb[1] * scale, rgb[2] * scale]
            } else {
                [quant(rgb[0]), quant(rgb[1]), quant(rgb[2])]
            };
            if tint_mix > 1e-4 {
                let qy = luma(out);
                out = [
                    out[0] + (qy * tint[0] - out[0]) * tint_mix,
                    out[1] + (qy * tint[1] - out[1]) * tint_mix,
                    out[2] + (qy * tint[2] - out[2]) * tint_mix,
                ];
            }
            *px = mix_premul(*px, premul(out, a), mix);
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 8. VAMPIRE Edge Detection
// ---------------------------------------------------------------------------

pub struct EdgeDetection;

static EDGE_DET_PARAMS: &[ParamDef] = &[
    ParamDef::popup("mode", "Display Mode", EDGE_MODES, 2),
    ParamDef::slider("strength", "Edge Gain", 2.4, 0.1, 10.0, 0.5, 6.0, 2),
    ParamDef::slider("threshold", "Threshold", 0.08, 0.0, 1.0, 0.0, 0.6, 3),
    ParamDef::color("edge_color", "Neon / Ink Color", [0.95, 0.18, 0.52, 1.0]),
    ParamDef::checkbox("invert", "Invert", false),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static EDGE_DET_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.stylize.edge_detection",
    name: "VAMPIRE Edge Detection",
    category: CAT_STYLIZE,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Sobel directional gradient edge detector supporting neon edges, source-colored edges, and ink overlay modes.",
    abi_version: 1,
    params: EDGE_DET_PARAMS,
};

impl VampireEffect for EdgeDetection {
    fn manifest(&self) -> &'static EffectManifest { &EDGE_DET_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let mode = r.index(2);
        let gain = r.f32_clamped(2.4, 0.05, 20.0);
        let thresh = r.f32_clamped(0.08, 0.0, 1.0);
        let ecol = r.color([0.95, 0.18, 0.52, 1.0]);
        let invert = r.bool(false);
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_copy = ctx.pool.acquire(w, h);
        src_copy.pixels[..w*h].copy_from_slice(&pixels[..w*h]);
        let src_view = FrameSlice::new(w, h, &src_copy.pixels);

        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                let (rgb, a) = unpremul(src_copy.pixels[idx]);
                if a <= 1e-6 { continue; }
                let g = sobel_grad(src_view, x as isize, y as isize, EdgeMode::Clamp);
                let mut e = ((g[2] - thresh).max(0.0) * gain).clamp(0.0, 1.5);
                if invert { e = (1.0 - e).clamp(0.0, 1.0); }
                let out_rgb = match mode {
                    0 => [e, e, e],
                    1 => [rgb[0] * e * 1.4, rgb[1] * e * 1.4, rgb[2] * e * 1.4],
                    2 => [
                        (rgb[0] * 0.2 + ecol[0] * e).min(1.5),
                        (rgb[1] * 0.2 + ecol[1] * e).min(1.5),
                        (rgb[2] * 0.2 + ecol[2] * e).min(1.5),
                    ],
                    _ => [
                        rgb[0] * (1.0 - e.min(1.0)) + ecol[0] * e.min(1.0),
                        rgb[1] * (1.0 - e.min(1.0)) + ecol[1] * e.min(1.0),
                        rgb[2] * (1.0 - e.min(1.0)) + ecol[2] * e.min(1.0),
                    ],
                };
                pixels[idx] = mix_premul(pixels[idx], premul(out_rgb, a), mix);
            }
        }
        ctx.pool.release(src_copy);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 9. VAMPIRE Sketch
// ---------------------------------------------------------------------------

pub struct Sketch;

static SKETCH_PARAMS: &[ParamDef] = &[
    ParamDef::slider("edge_weight", "Contour Weight", 1.8, 0.0, 5.0, 0.0, 3.5, 2),
    ParamDef::slider("hatch_density", "Hatch Density", 4.5, 1.0, 20.0, 2.0, 12.0, 1),
    ParamDef::slider("contrast", "Shade Contrast", 1.3, 0.5, 3.0, 0.7, 2.2, 2),
    ParamDef::color("ink_color", "Ink Color", [0.09, 0.08, 0.12, 1.0]),
    ParamDef::color("paper_color", "Paper Color", [0.95, 0.92, 0.86, 1.0]),
    ParamDef::slider("color_blend", "Color Wash (%)", 20.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static SKETCH_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.stylize.sketch",
    name: "VAMPIRE Sketch",
    category: CAT_STYLIZE,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Hand-drawn ink contour & cross-hatch pencil sketch renderer with adjustable paper tone and color wash.",
    abi_version: 1,
    params: SKETCH_PARAMS,
};

impl VampireEffect for Sketch {
    fn manifest(&self) -> &'static EffectManifest { &SKETCH_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let ew = r.f32_clamped(1.8, 0.0, 8.0);
        let dens = r.f32_clamped(4.5, 0.5, 30.0) / ctx.frame.scale.max(0.1);
        let contrast = r.f32_clamped(1.3, 0.3, 4.0);
        let ink = r.color([0.09, 0.08, 0.12, 1.0]);
        let paper = r.color([0.95, 0.92, 0.86, 1.0]);
        let wash = r.f32_clamped(20.0, 0.0, 100.0) / 100.0;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_copy = ctx.pool.acquire(w, h);
        src_copy.pixels[..w*h].copy_from_slice(&pixels[..w*h]);
        let src_view = FrameSlice::new(w, h, &src_copy.pixels);

        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                let (rgb, a) = unpremul(src_copy.pixels[idx]);
                if a <= 1e-6 { continue; }
                let lum = ((luma(rgb) - 0.5) * contrast + 0.5).clamp(0.0, 1.0);
                let edge = (sobel_grad(src_view, x as isize, y as isize, EdgeMode::Clamp)[2] * ew).clamp(0.0, 1.0);

                // Diagonal cross-hatching patterns activated across shadow tiers
                let h1 = ((x as f32 + y as f32) / dens).sin();
                let h2 = ((x as f32 - y as f32) / dens).sin();
                let mut shade = 0.0f32;
                if lum < 0.65 && h1 > 0.35 { shade += 0.45; }
                if lum < 0.35 && h2 > 0.35 { shade += 0.55; }
                if lum < 0.16 { shade = shade.max(0.85); }
                let ink_amt = (edge + shade * 0.75).clamp(0.0, 1.0);

                let paper_rgb = [
                    paper[0] + (rgb[0] - paper[0]) * wash,
                    paper[1] + (rgb[1] - paper[1]) * wash,
                    paper[2] + (rgb[2] - paper[2]) * wash,
                ];
                let out_rgb = [
                    paper_rgb[0] + (ink[0] - paper_rgb[0]) * ink_amt,
                    paper_rgb[1] + (ink[1] - paper_rgb[1]) * ink_amt,
                    paper_rgb[2] + (ink[2] - paper_rgb[2]) * ink_amt,
                ];
                pixels[idx] = mix_premul(pixels[idx], premul(out_rgb, a), mix);
            }
        }
        ctx.pool.release(src_copy);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 10. VAMPIRE Cartoon
// ---------------------------------------------------------------------------

pub struct Cartoon;

static CARTOON_PARAMS: &[ParamDef] = &[
    ParamDef::slider("levels", "Cel Shade Levels", 5.0, 2.0, 16.0, 2.0, 10.0, 0),
    ParamDef::slider("smooth_radius", "Color Smooth Radius", 3.5, 0.0, 20.0, 0.0, 10.0, 1),
    ParamDef::slider("edge_thresh", "Ink Edge Threshold", 0.18, 0.02, 1.0, 0.05, 0.6, 2),
    ParamDef::slider("edge_strength", "Ink Thickness / Gain", 3.2, 0.0, 10.0, 0.0, 6.0, 2),
    ParamDef::color("edge_color", "Outline Color", [0.04, 0.03, 0.06, 1.0]),
    ParamDef::slider("saturation", "Color Boost", 1.35, 0.0, 2.5, 0.5, 2.0, 2),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static CARTOON_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.stylize.cartoon",
    name: "VAMPIRE Cartoon",
    category: CAT_STYLIZE,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Cel-shaded illustration look combining smoothed flat color regions, luminance quantization, saturation boost, and inked contours.",
    abi_version: 1,
    params: CARTOON_PARAMS,
};

impl VampireEffect for Cartoon {
    fn manifest(&self) -> &'static EffectManifest { &CARTOON_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let levels = r.f32_clamped(5.0, 2.0, 32.0).round();
        let rad = ctx.frame.px(r.f32_clamped(3.5, 0.0, 40.0));
        let e_thresh = r.f32_clamped(0.18, 0.01, 2.0);
        let e_gain = r.f32_clamped(3.2, 0.0, 20.0);
        let ecol = r.color([0.04, 0.03, 0.06, 1.0]);
        let sat = r.f32_clamped(1.35, 0.0, 3.0);
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_copy = ctx.pool.acquire(w, h);
        src_copy.pixels[..w*h].copy_from_slice(&pixels[..w*h]);
        let src_view = FrameSlice::new(w, h, &src_copy.pixels);

        let mut smoothed = ctx.pool.acquire(w, h);
        fast_gaussian_blur(src_view, &mut smoothed.pixels, rad, rad, 1, EdgeMode::Clamp, ctx.pool);

        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                let (srgb, a) = unpremul(smoothed.pixels[idx]);
                if a <= 1e-6 { continue; }
                let y_val = luma(srgb);
                let qy = (y_val.clamp(0.0, 1.0) * (levels - 1.0)).round() / (levels - 1.0);
                let scale = if y_val > 1e-4 { qy / y_val } else { 0.0 };
                let cel = adjust_saturation([srgb[0] * scale, srgb[1] * scale, srgb[2] * scale], sat);

                let g = sobel_grad(src_view, x as isize, y as isize, EdgeMode::Clamp)[2];
                let edge = ((g - e_thresh).max(0.0) * e_gain).clamp(0.0, 1.0);
                let out_rgb = [
                    cel[0] + (ecol[0] - cel[0]) * edge,
                    cel[1] + (ecol[1] - cel[1]) * edge,
                    cel[2] + (ecol[2] - cel[2]) * edge,
                ];
                pixels[idx] = mix_premul(pixels[idx], premul(out_rgb, a), mix);
            }
        }
        ctx.pool.release(src_copy);
        ctx.pool.release(smoothed);
        Ok(())
    }
}
