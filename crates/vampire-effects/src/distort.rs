//! Category C: Distortion effects (9 complete effects).

use crate::{EDGE_MODE_OPTIONS, EffectRenderCtx, VampireEffect};
use std::f32::consts::{PI, TAU};
use vampire_core::color::{premul, unpremul};
use vampire_core::filter::{fast_exp_neg, fast_gaussian_blur};
use vampire_core::noise::{curl_2d, fbm_3d, hash2, value_noise_2d};
use vampire_core::{EdgeMode, FrameSlice};
use vampire_params::{EffectManifest, FlatReader, ParamDef};

const CAT_DISTORT: &str = "VAMPIRE Distortion";
const WAVE_TYPES: &[&str] = &["Sine", "Triangle", "Sharp Crest"];
const DISP_MODES: &[&str] = &["Self Luminance Gradient", "Red/Green Offset", "Procedural Glass"];

pub fn register(out: &mut Vec<Box<dyn VampireEffect>>) {
    out.push(Box::new(LensDistortion));
    out.push(Box::new(WaveDistortion));
    out.push(Box::new(Turbulence));
    out.push(Box::new(HeatHaze));
    out.push(Box::new(Ripple));
    out.push(Box::new(Displacement));
    out.push(Box::new(ChromaticAberration));
    out.push(Box::new(Fisheye));
    out.push(Box::new(PixelDistortion));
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
// 1. VAMPIRE Lens Distortion
// ---------------------------------------------------------------------------

pub struct LensDistortion;

static LENS_DISTORTION_PARAMS: &[ParamDef] = &[
    ParamDef::slider("k1", "Curvature (Barrel / Pincushion)", -0.35, -1.5, 1.5, -1.0, 1.0, 3),
    ParamDef::slider("k2", "Edge Curvature (k2)", 0.0, -1.0, 1.0, -0.5, 0.5, 3),
    ParamDef::slider("zoom", "Zoom Compensation", 1.0, 0.3, 2.5, 0.5, 1.8, 2),
    ParamDef::point("center", "Optical Center", [0.5, 0.5]),
    ParamDef::slider("chroma", "Chromatic Dispersion", 0.08, 0.0, 1.0, 0.0, 0.5, 3),
    ParamDef::popup("edge_mode", "Edge Mode", EDGE_MODE_OPTIONS, 1),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static LENS_DISTORTION_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.distort.lens_distortion",
    name: "VAMPIRE Lens Distortion",
    category: CAT_DISTORT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Brown-Conrady barrel and pincushion optical lens warp with zoom compensation and subtle chromatic edge dispersion.",
    abi_version: 1,
    params: LENS_DISTORTION_PARAMS,
};

impl VampireEffect for LensDistortion {
    fn manifest(&self) -> &'static EffectManifest { &LENS_DISTORTION_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let k1 = r.f32_clamped(-0.35, -3.0, 3.0);
        let k2 = r.f32_clamped(0.0, -2.0, 2.0);
        let zoom = r.f32_clamped(1.0, 0.1, 5.0);
        let center = r.point([ctx.frame.width as f32 * 0.5, ctx.frame.height as f32 * 0.5]);
        let chroma = r.f32_clamped(0.08, 0.0, 2.0);
        let edge = EdgeMode::from_index(r.index(1));
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_copy = ctx.pool.acquire(w, h);
        src_copy.pixels[..w*h].copy_from_slice(&pixels[..w*h]);
        let src_view = FrameSlice::new(w, h, &src_copy.pixels);
        let norm = ((w.max(1) as f32).min(h.max(1) as f32)) * 0.5;
        let inv_zoom = 1.0 / zoom.max(0.05);

        for y in 0..h {
            let dy = (y as f32 - center[1]) / norm;
            for x in 0..w {
                let dx = (x as f32 - center[0]) / norm;
                let r2 = dx * dx + dy * dy;
                let f = (1.0 + k1 * r2 + k2 * r2 * r2) * inv_zoom;
                let warped = if chroma > 1e-3 {
                    let pr = src_view.sample_bilinear(center[0] + dx * f * (1.0 - chroma * 0.12) * norm, center[1] + dy * f * (1.0 - chroma * 0.12) * norm, edge);
                    let pg = src_view.sample_bilinear(center[0] + dx * f * norm, center[1] + dy * f * norm, edge);
                    let pb = src_view.sample_bilinear(center[0] + dx * f * (1.0 + chroma * 0.12) * norm, center[1] + dy * f * (1.0 + chroma * 0.12) * norm, edge);
                    let (rr, ar) = unpremul(pr);
                    let (gg, ag) = unpremul(pg);
                    let (bb, ab) = unpremul(pb);
                    premul([rr[0], gg[1], bb[2]], (ar + ag + ab) / 3.0)
                } else {
                    src_view.sample_bilinear(center[0] + dx * f * norm, center[1] + dy * f * norm, edge)
                };
                pixels[y * w + x] = mix_premul(pixels[y * w + x], warped, mix);
            }
        }
        ctx.pool.release(src_copy);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 2. VAMPIRE Wave Distortion
// ---------------------------------------------------------------------------

pub struct WaveDistortion;

static WAVE_PARAMS: &[ParamDef] = &[
    ParamDef::popup("wave_type", "Wave Type", WAVE_TYPES, 0),
    ParamDef::slider("amp_x", "Amplitude X", 16.0, 0.0, 200.0, 0.0, 80.0, 1),
    ParamDef::slider("amp_y", "Amplitude Y", 8.0, 0.0, 200.0, 0.0, 80.0, 1),
    ParamDef::slider("frequency", "Wave Frequency", 6.0, 0.2, 60.0, 0.5, 30.0, 2),
    ParamDef::angle("direction", "Direction", 0.0),
    ParamDef::slider("phase", "Phase (deg)", 0.0, -3600.0, 3600.0, -360.0, 360.0, 1),
    ParamDef::slider("speed", "Wave Speed", 2.0, -20.0, 20.0, -10.0, 10.0, 2),
    ParamDef::popup("edge_mode", "Edge Mode", EDGE_MODE_OPTIONS, 2),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static WAVE_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.distort.wave_distortion",
    name: "VAMPIRE Wave Distortion",
    category: CAT_DISTORT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Harmonic traveling sine/triangle spatial wave displacement with arbitrary orientation and independent XY amplitude.",
    abi_version: 1,
    params: WAVE_PARAMS,
};

impl VampireEffect for WaveDistortion {
    fn manifest(&self) -> &'static EffectManifest { &WAVE_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let wtype = r.index(0);
        let ax = ctx.frame.px(r.f32_clamped(16.0, 0.0, 400.0));
        let ay = ctx.frame.px(r.f32_clamped(8.0, 0.0, 400.0));
        let freq = r.f32_clamped(6.0, 0.05, 100.0);
        let dir = r.f32(0.0) * PI / 180.0;
        let phase = r.f32(0.0) * PI / 180.0 + ctx.frame.time as f32 * r.f32(2.0) * TAU * 0.5;
        let edge = EdgeMode::from_index(r.index(2));
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_copy = ctx.pool.acquire(w, h);
        src_copy.pixels[..w*h].copy_from_slice(&pixels[..w*h]);
        let src_view = FrameSlice::new(w, h, &src_copy.pixels);
        let wf = w.max(1) as f32;
        let hf = h.max(1) as f32;
        let (sa, ca) = dir.sin_cos();

        for y in 0..h {
            let ny = y as f32 / hf;
            for x in 0..w {
                let nx = x as f32 / wf;
                let u = nx * ca + ny * sa;
                let v = -nx * sa + ny * ca;
                let p1 = u * freq * TAU + phase;
                let p2 = v * freq * TAU * 0.7 + phase * 1.15;
                let wave = |ang: f32| match wtype {
                    1 => {
                        let f = (ang / TAU).rem_euclid(1.0);
                        1.0 - 4.0 * (f - 0.5).abs()
                    }
                    2 => {
                        let s = ang.sin();
                        s * s.abs()
                    }
                    _ => ang.sin(),
                };
                let sx = x as f32 + wave(p1) * ax;
                let sy = y as f32 + wave(p2) * ay;
                let warped = src_view.sample_bilinear(sx, sy, edge);
                pixels[y * w + x] = mix_premul(pixels[y * w + x], warped, mix);
            }
        }
        ctx.pool.release(src_copy);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 3. VAMPIRE Turbulence
// ---------------------------------------------------------------------------

pub struct Turbulence;

static TURBULENCE_PARAMS: &[ParamDef] = &[
    ParamDef::slider("amount", "Displacement Amount", 28.0, 0.0, 300.0, 0.0, 120.0, 1),
    ParamDef::slider("frequency", "Noise Scale", 4.5, 0.2, 30.0, 0.5, 16.0, 2),
    ParamDef::slider("octaves", "Complexity", 3.0, 1.0, 5.0, 1.0, 5.0, 0),
    ParamDef::slider("evolution", "Evolution", 0.0, -3600.0, 3600.0, 0.0, 360.0, 1),
    ParamDef::slider("speed", "Evolution Speed", 0.8, 0.0, 10.0, 0.0, 4.0, 2),
    ParamDef::slider("seed", "Seed", 101.0, 0.0, 10000.0, 0.0, 1000.0, 0),
    ParamDef::popup("edge_mode", "Edge Mode", EDGE_MODE_OPTIONS, 2),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static TURBULENCE_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.distort.turbulence",
    name: "VAMPIRE Turbulence",
    category: CAT_DISTORT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Organic multi-octave FBM curl fluid turbulence displacement.",
    abi_version: 1,
    params: TURBULENCE_PARAMS,
};

impl VampireEffect for Turbulence {
    fn manifest(&self) -> &'static EffectManifest { &TURBULENCE_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let amt = ctx.frame.px(r.f32_clamped(28.0, 0.0, 500.0));
        let freq = r.f32_clamped(4.5, 0.1, 40.0);
        let oct = r.f32_clamped(3.0, 1.0, 5.0).round() as usize;
        let evol = r.f32(0.0) / 180.0 + ctx.frame.time as f32 * r.f32_clamped(0.8, 0.0, 20.0);
        let seed = r.f32_clamped(101.0, 0.0, 100000.0).round() as u32;
        let edge = EdgeMode::from_index(r.index(2));
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || amt <= 0.05 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_copy = ctx.pool.acquire(w, h);
        src_copy.pixels[..w*h].copy_from_slice(&pixels[..w*h]);
        let src_view = FrameSlice::new(w, h, &src_copy.pixels);
        let min_dim = (w as f32).min(h as f32).max(1.0);

        for y in 0..h {
            let ny = y as f32 / min_dim * freq;
            for x in 0..w {
                let nx = x as f32 / min_dim * freq;
                let c = curl_2d(nx, ny, evol, oct, seed);
                let warped = src_view.sample_bilinear(x as f32 + c[0] * amt * 0.12, y as f32 + c[1] * amt * 0.12, edge);
                pixels[y * w + x] = mix_premul(pixels[y * w + x], warped, mix);
            }
        }
        ctx.pool.release(src_copy);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 4. VAMPIRE Heat Haze
// ---------------------------------------------------------------------------

pub struct HeatHaze;

static HEAT_HAZE_PARAMS: &[ParamDef] = &[
    ParamDef::slider("intensity", "Haze Intensity", 14.0, 0.0, 120.0, 0.0, 50.0, 1),
    ParamDef::slider("frequency", "Wave Scale", 12.0, 1.0, 60.0, 2.0, 35.0, 1),
    ParamDef::slider("rise_speed", "Rise Speed", 3.5, 0.0, 20.0, 0.0, 10.0, 2),
    ParamDef::slider("soften", "Shimmer Blur", 1.5, 0.0, 15.0, 0.0, 8.0, 1),
    ParamDef::slider("falloff_top", "Top Falloff", 0.15, 0.0, 1.0, 0.0, 0.8, 2),
    ParamDef::slider("seed", "Seed", 313.0, 0.0, 10000.0, 0.0, 1000.0, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static HEAT_HAZE_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.distort.heat_haze",
    name: "VAMPIRE Heat Haze",
    category: CAT_DISTORT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Rising atmospheric thermal refraction shimmer with optional vertical horizon falloff and shimmer softness.",
    abi_version: 1,
    params: HEAT_HAZE_PARAMS,
};

impl VampireEffect for HeatHaze {
    fn manifest(&self) -> &'static EffectManifest { &HEAT_HAZE_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let amt = ctx.frame.px(r.f32_clamped(14.0, 0.0, 250.0));
        let freq = r.f32_clamped(12.0, 0.5, 100.0);
        let rise = r.f32_clamped(3.5, 0.0, 30.0);
        let soften = ctx.frame.px(r.f32_clamped(1.5, 0.0, 30.0));
        let top_fall = r.f32_clamped(0.15, 0.0, 1.0);
        let seed = r.f32_clamped(313.0, 0.0, 100000.0).round() as u32;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_copy = ctx.pool.acquire(w, h);
        if soften > 0.1 {
            fast_gaussian_blur(FrameSlice::new(w, h, pixels), &mut src_copy.pixels, soften, soften * 0.5, 1, EdgeMode::Clamp, ctx.pool);
        } else {
            src_copy.pixels[..w*h].copy_from_slice(&pixels[..w*h]);
        }
        let src_view = FrameSlice::new(w, h, &src_copy.pixels);
        let min_dim = (w as f32).min(h as f32).max(1.0);
        let hf = h.max(1) as f32;
        let t_off = ctx.frame.time as f32 * rise;

        for y in 0..h {
            let ny_v = y as f32 / hf;
            let mask_y = if top_fall > 1e-3 { ((ny_v / top_fall).clamp(0.0, 1.0)).powf(0.7) } else { 1.0 };
            let ny = y as f32 / min_dim * freq + t_off;
            for x in 0..w {
                let nx = x as f32 / min_dim * freq;
                let dx = fbm_3d(nx, ny, t_off * 0.35, 2, seed) * amt * mask_y;
                let dy = fbm_3d(nx + 13.7, ny * 0.8, t_off * 0.35, 2, seed.wrapping_add(19)) * amt * 0.65 * mask_y;
                let warped = src_view.sample_bilinear(x as f32 + dx, y as f32 + dy, EdgeMode::Clamp);
                pixels[y * w + x] = mix_premul(pixels[y * w + x], warped, mix);
            }
        }
        ctx.pool.release(src_copy);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 5. VAMPIRE Ripple
// ---------------------------------------------------------------------------

pub struct Ripple;

static RIPPLE_PARAMS: &[ParamDef] = &[
    ParamDef::point("center", "Ripple Origin", [0.5, 0.5]),
    ParamDef::slider("amplitude", "Amplitude", 18.0, 0.0, 150.0, 0.0, 60.0, 1),
    ParamDef::slider("wavelength", "Wavelength (px)", 48.0, 4.0, 300.0, 8.0, 160.0, 1),
    ParamDef::slider("phase", "Phase (deg)", 0.0, -3600.0, 3600.0, -360.0, 360.0, 1),
    ParamDef::slider("speed", "Wave Speed", 2.5, -20.0, 20.0, -10.0, 10.0, 2),
    ParamDef::slider("damping", "Radial Damping", 1.8, 0.0, 8.0, 0.0, 5.0, 2),
    ParamDef::popup("edge_mode", "Edge Mode", EDGE_MODE_OPTIONS, 2),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static RIPPLE_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.distort.ripple",
    name: "VAMPIRE Ripple",
    category: CAT_DISTORT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Concentric damped radial wave ripples emanating outward from any center point.",
    abi_version: 1,
    params: RIPPLE_PARAMS,
};

impl VampireEffect for Ripple {
    fn manifest(&self) -> &'static EffectManifest { &RIPPLE_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let center = r.point([ctx.frame.width as f32 * 0.5, ctx.frame.height as f32 * 0.5]);
        let amp = ctx.frame.px(r.f32_clamped(18.0, 0.0, 300.0));
        let wave_len = ctx.frame.px(r.f32_clamped(48.0, 2.0, 600.0)).max(2.0);
        let phase = r.f32(0.0) * PI / 180.0 + ctx.frame.time as f32 * r.f32(2.5) * TAU;
        let damp = r.f32_clamped(1.8, 0.0, 12.0);
        let edge = EdgeMode::from_index(r.index(2));
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || amp <= 0.05 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_copy = ctx.pool.acquire(w, h);
        src_copy.pixels[..w*h].copy_from_slice(&pixels[..w*h]);
        let src_view = FrameSlice::new(w, h, &src_copy.pixels);
        let min_dim = (w as f32).min(h as f32).max(1.0);
        let inv_wl = TAU / wave_len;

        for y in 0..h {
            let dy = y as f32 - center[1];
            for x in 0..w {
                let dx = x as f32 - center[0];
                let d = (dx * dx + dy * dy).sqrt();
                if d < 1e-3 { continue; }
                let att = fast_exp_neg((d / min_dim) * damp);
                let disp = (d * inv_wl - phase).sin() * amp * att;
                let sx = x as f32 + (dx / d) * disp;
                let sy = y as f32 + (dy / d) * disp;
                let warped = src_view.sample_bilinear(sx, sy, edge);
                pixels[y * w + x] = mix_premul(pixels[y * w + x], warped, mix);
            }
        }
        ctx.pool.release(src_copy);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 6. VAMPIRE Displacement
// ---------------------------------------------------------------------------

pub struct Displacement;

static DISPLACEMENT_PARAMS: &[ParamDef] = &[
    ParamDef::popup("map_source", "Map Source", DISP_MODES, 0),
    ParamDef::slider("shift_x", "Max Horizontal Shift", 26.0, -250.0, 250.0, -100.0, 100.0, 1),
    ParamDef::slider("shift_y", "Max Vertical Shift", 26.0, -250.0, 250.0, -100.0, 100.0, 1),
    ParamDef::slider("smooth", "Pre-Smooth Map", 3.0, 0.0, 40.0, 0.0, 20.0, 1),
    ParamDef::slider("scale", "Procedural Scale", 6.0, 0.5, 30.0, 1.0, 20.0, 1),
    ParamDef::slider("seed", "Seed", 55.0, 0.0, 10000.0, 0.0, 1000.0, 0),
    ParamDef::popup("edge_mode", "Edge Mode", EDGE_MODE_OPTIONS, 2),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static DISPLACEMENT_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.distort.displacement",
    name: "VAMPIRE Displacement",
    category: CAT_DISTORT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Refractive optical displacement driven by self luminance gradients, RGB channel offsets, or procedural frosted-glass maps.",
    abi_version: 1,
    params: DISPLACEMENT_PARAMS,
};

impl VampireEffect for Displacement {
    fn manifest(&self) -> &'static EffectManifest { &DISPLACEMENT_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let mode = r.index(0);
        let sx_max = ctx.frame.px(r.f32_clamped(26.0, -500.0, 500.0));
        let sy_max = ctx.frame.px(r.f32_clamped(26.0, -500.0, 500.0));
        let smooth = ctx.frame.px(r.f32_clamped(3.0, 0.0, 80.0));
        let pscale = r.f32_clamped(6.0, 0.2, 50.0);
        let seed = r.f32_clamped(55.0, 0.0, 100000.0).round() as u32;
        let edge = EdgeMode::from_index(r.index(2));
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_copy = ctx.pool.acquire(w, h);
        src_copy.pixels[..w*h].copy_from_slice(&pixels[..w*h]);
        let src_view = FrameSlice::new(w, h, &src_copy.pixels);

        let mut map_buf = ctx.pool.acquire(w, h);
        if smooth > 0.1 && mode != 2 {
            fast_gaussian_blur(src_view, &mut map_buf.pixels, smooth, smooth, 1, edge, ctx.pool);
        } else {
            map_buf.pixels[..w*h].copy_from_slice(&pixels[..w*h]);
        }
        let map_view = FrameSlice::new(w, h, &map_buf.pixels);
        let min_dim = (w as f32).min(h as f32).max(1.0);

        for y in 0..h {
            for x in 0..w {
                let (dx, dy) = match mode {
                    1 => {
                        let (rgb, _) = unpremul(map_view.get_pixel(x as isize, y as isize, edge));
                        ((rgb[0] - 0.5) * 2.0 * sx_max, (rgb[1] - 0.5) * 2.0 * sy_max)
                    }
                    2 => {
                        let nx = x as f32 / min_dim * pscale;
                        let ny = y as f32 / min_dim * pscale;
                        let n1 = value_noise_2d(nx, ny, seed) * 2.0 - 1.0;
                        let n2 = value_noise_2d(nx + 7.3, ny + 4.1, seed.wrapping_add(13)) * 2.0 - 1.0;
                        (n1 * sx_max, n2 * sy_max)
                    }
                    _ => {
                        let lx = map_view.sample_luma(x as isize + 1, y as isize, edge)
                            - map_view.sample_luma(x as isize - 1, y as isize, edge);
                        let ly = map_view.sample_luma(x as isize, y as isize + 1, edge)
                            - map_view.sample_luma(x as isize, y as isize - 1, edge);
                        (lx * sx_max * 2.2, ly * sy_max * 2.2)
                    }
                };
                let warped = src_view.sample_bilinear(x as f32 + dx, y as f32 + dy, edge);
                pixels[y * w + x] = mix_premul(pixels[y * w + x], warped, mix);
            }
        }
        ctx.pool.release(src_copy);
        ctx.pool.release(map_buf);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 7. VAMPIRE Chromatic Aberration
// ---------------------------------------------------------------------------

pub struct ChromaticAberration;

static CHROMA_PARAMS: &[ParamDef] = &[
    ParamDef::slider("radial_amount", "Radial Amount", 18.0, -150.0, 150.0, -60.0, 60.0, 1),
    ParamDef::slider("lateral_x", "Lateral Shift X", 2.0, -100.0, 100.0, -40.0, 40.0, 1),
    ParamDef::slider("lateral_y", "Lateral Shift Y", 0.0, -100.0, 100.0, -40.0, 40.0, 1),
    ParamDef::point("center", "Optical Center", [0.5, 0.5]),
    ParamDef::slider("falloff", "Edge Falloff", 1.6, 0.4, 4.0, 0.5, 3.0, 2),
    ParamDef::slider("samples", "Spectral Samples", 5.0, 3.0, 11.0, 3.0, 9.0, 0),
    ParamDef::popup("edge_mode", "Edge Mode", EDGE_MODE_OPTIONS, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static CHROMA_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.distort.chromatic_aberration",
    name: "VAMPIRE Chromatic Aberration",
    category: CAT_DISTORT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Multi-sample spectral R/G/B lens dispersion with radial edge falloff and lateral prism offset.",
    abi_version: 1,
    params: CHROMA_PARAMS,
};

impl VampireEffect for ChromaticAberration {
    fn manifest(&self) -> &'static EffectManifest { &CHROMA_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let radial = ctx.frame.px(r.f32_clamped(18.0, -300.0, 300.0));
        let lat_x = ctx.frame.px(r.f32_clamped(2.0, -200.0, 200.0));
        let lat_y = ctx.frame.px(r.f32_clamped(0.0, -200.0, 200.0));
        let center = r.point([ctx.frame.width as f32 * 0.5, ctx.frame.height as f32 * 0.5]);
        let falloff = r.f32_clamped(1.6, 0.25, 5.0);
        let samples = r.f32_clamped(5.0, 3.0, 11.0).round() as usize;
        let edge = EdgeMode::from_index(r.index(0));
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_copy = ctx.pool.acquire(w, h);
        src_copy.pixels[..w*h].copy_from_slice(&pixels[..w*h]);
        let src_view = FrameSlice::new(w, h, &src_copy.pixels);
        let max_rad = (0.5 * ((w as f32).powi(2) + (h as f32).powi(2)).sqrt()).max(1.0);

        for y in 0..h {
            let fy = y as f32;
            let dy = fy - center[1];
            for x in 0..w {
                let fx = x as f32;
                let dx = fx - center[0];
                let dist = (dx * dx + dy * dy).sqrt();
                let norm_r = (dist / max_rad).powf(falloff);
                let (ux, uy) = if dist > 1e-4 { (dx / dist, dy / dist) } else { (0.0, 0.0) };
                let shift_x = ux * radial * norm_r + lat_x;
                let shift_y = uy * radial * norm_r + lat_y;

                let (mut sum_rgb, mut sum_w, mut sum_a) = ([0.0f32; 3], [0.0f32; 3], 0.0f32);
                for s in 0..samples {
                    let t = if samples <= 1 { 0.0 } else { (s as f32 / (samples - 1) as f32) * 2.0 - 1.0 };
                    let (s_rgb, s_a) = unpremul(src_view.sample_bilinear(fx - shift_x * t, fy - shift_y * t, edge));
                    let wr = (1.0 - (t + 0.75).abs() * 0.95).max(0.0);
                    let wg = (1.0 - t.abs() * 1.15).max(0.0);
                    let wb = (1.0 - (t - 0.75).abs() * 0.95).max(0.0);
                    sum_rgb[0] += s_rgb[0] * wr; sum_rgb[1] += s_rgb[1] * wg; sum_rgb[2] += s_rgb[2] * wb;
                    sum_w[0] += wr; sum_w[1] += wg; sum_w[2] += wb;
                    sum_a += s_a;
                }
                let out_px = premul(
                    [
                        if sum_w[0] > 1e-5 { sum_rgb[0] / sum_w[0] } else { 0.0 },
                        if sum_w[1] > 1e-5 { sum_rgb[1] / sum_w[1] } else { 0.0 },
                        if sum_w[2] > 1e-5 { sum_rgb[2] / sum_w[2] } else { 0.0 },
                    ],
                    sum_a / samples as f32,
                );
                pixels[y * w + x] = mix_premul(pixels[y * w + x], out_px, mix);
            }
        }
        ctx.pool.release(src_copy);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 8. VAMPIRE Fisheye
// ---------------------------------------------------------------------------

pub struct Fisheye;

static FISHEYE_PARAMS: &[ParamDef] = &[
    ParamDef::slider("strength", "Fisheye Strength", 0.75, -1.5, 2.0, -1.0, 1.5, 2),
    ParamDef::slider("radius", "Lens Radius", 1.0, 0.2, 2.5, 0.4, 1.6, 2),
    ParamDef::slider("zoom", "Scale / Zoom", 1.0, 0.3, 3.0, 0.5, 2.0, 2),
    ParamDef::point("center", "Center", [0.5, 0.5]),
    ParamDef::slider("chroma", "Edge Chromatic Fringe", 0.12, 0.0, 1.0, 0.0, 0.5, 3),
    ParamDef::popup("edge_mode", "Edge Mode", EDGE_MODE_OPTIONS, 1),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static FISHEYE_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.distort.fisheye",
    name: "VAMPIRE Fisheye",
    category: CAT_DISTORT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Wide-angle spherical fisheye optical lens mapping with optional edge chromatic dispersion.",
    abi_version: 1,
    params: FISHEYE_PARAMS,
};

impl VampireEffect for Fisheye {
    fn manifest(&self) -> &'static EffectManifest { &FISHEYE_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let strength = r.f32_clamped(0.75, -2.5, 3.0);
        let rad_scale = r.f32_clamped(1.0, 0.1, 4.0);
        let zoom = r.f32_clamped(1.0, 0.1, 5.0);
        let center = r.point([ctx.frame.width as f32 * 0.5, ctx.frame.height as f32 * 0.5]);
        let chroma = r.f32_clamped(0.12, 0.0, 1.5);
        let edge = EdgeMode::from_index(r.index(1));
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_copy = ctx.pool.acquire(w, h);
        src_copy.pixels[..w*h].copy_from_slice(&pixels[..w*h]);
        let src_view = FrameSlice::new(w, h, &src_copy.pixels);
        let max_r = 0.5 * ((w as f32).powi(2) + (h as f32).powi(2)).sqrt() * rad_scale;
        let inv_zoom = 1.0 / zoom.max(0.05);

        for y in 0..h {
            let dy = (y as f32 - center[1]) / max_r;
            for x in 0..w {
                let dx = (x as f32 - center[0]) / max_r;
                let dist = (dx * dx + dy * dy).sqrt();
                let factor = if dist > 1e-5 && strength.abs() > 1e-4 {
                    if strength > 0.0 {
                        let k = strength * 1.4;
                        let rd = dist.clamp(0.0, 1.5);
                        (rd * k).atan() / (rd * k.atan().max(1e-4)) * inv_zoom
                    } else {
                        (1.0 + strength * 0.5 * dist * dist).max(0.15) * inv_zoom
                    }
                } else {
                    inv_zoom
                };
                let warped = if chroma > 1e-3 {
                    let pr = src_view.sample_bilinear(center[0] + dx * factor * (1.0 - chroma * 0.1) * max_r, center[1] + dy * factor * (1.0 - chroma * 0.1) * max_r, edge);
                    let pg = src_view.sample_bilinear(center[0] + dx * factor * max_r, center[1] + dy * factor * max_r, edge);
                    let pb = src_view.sample_bilinear(center[0] + dx * factor * (1.0 + chroma * 0.1) * max_r, center[1] + dy * factor * (1.0 + chroma * 0.1) * max_r, edge);
                    let (rr, ar) = unpremul(pr);
                    let (gg, ag) = unpremul(pg);
                    let (bb, ab) = unpremul(pb);
                    premul([rr[0], gg[1], bb[2]], (ar + ag + ab) / 3.0)
                } else {
                    src_view.sample_bilinear(center[0] + dx * factor * max_r, center[1] + dy * factor * max_r, edge)
                };
                pixels[y * w + x] = mix_premul(pixels[y * w + x], warped, mix);
            }
        }
        ctx.pool.release(src_copy);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 9. VAMPIRE Pixel Distortion
// ---------------------------------------------------------------------------

pub struct PixelDistortion;

static PIXEL_DISTORT_PARAMS: &[ParamDef] = &[
    ParamDef::slider("block_x", "Block Width", 18.0, 2.0, 160.0, 4.0, 96.0, 0),
    ParamDef::slider("block_y", "Block Height", 18.0, 2.0, 160.0, 4.0, 96.0, 0),
    ParamDef::slider("disp", "Tile Scramble Offset", 36.0, 0.0, 250.0, 0.0, 120.0, 1),
    ParamDef::slider("mosaic_mix", "Mosaic Pixelate (%)", 45.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("speed", "Animation Speed", 4.0, 0.0, 30.0, 0.0, 15.0, 1),
    ParamDef::slider("seed", "Seed", 909.0, 0.0, 10000.0, 0.0, 2000.0, 0),
    ParamDef::popup("edge_mode", "Edge Mode", EDGE_MODE_OPTIONS, 2),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static PIXEL_DISTORT_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.distort.pixel_distortion",
    name: "VAMPIRE Pixel Distortion",
    category: CAT_DISTORT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Quantized digital mosaic pixelation combined with deterministic per-tile scramble displacement.",
    abi_version: 1,
    params: PIXEL_DISTORT_PARAMS,
};

impl VampireEffect for PixelDistortion {
    fn manifest(&self) -> &'static EffectManifest { &PIXEL_DISTORT_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let bw = ctx.frame.px(r.f32_clamped(18.0, 2.0, 400.0)).max(2.0);
        let bh = ctx.frame.px(r.f32_clamped(18.0, 2.0, 400.0)).max(2.0);
        let disp = ctx.frame.px(r.f32_clamped(36.0, 0.0, 500.0));
        let mosaic = r.f32_clamped(45.0, 0.0, 100.0) / 100.0;
        let speed = r.f32_clamped(4.0, 0.0, 60.0);
        let seed_base = r.f32_clamped(909.0, 0.0, 100000.0).round() as u32;
        let edge = EdgeMode::from_index(r.index(2));
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_copy = ctx.pool.acquire(w, h);
        src_copy.pixels[..w*h].copy_from_slice(&pixels[..w*h]);
        let src_view = FrameSlice::new(w, h, &src_copy.pixels);
        let step_t = (ctx.frame.time as f32 * speed).floor() as u32;
        let seed = seed_base.wrapping_add(step_t.wrapping_mul(257));

        for y in 0..h {
            let ty = (y as f32 / bh).floor() as i32;
            let qy = (ty as f32 + 0.5) * bh;
            for x in 0..w {
                let tx = (x as f32 / bw).floor() as i32;
                let qx = (tx as f32 + 0.5) * bw;
                let dx = (hash2(tx, ty, seed) * 2.0 - 1.0) * disp;
                let dy = (hash2(tx, ty, seed.wrapping_add(31)) * 2.0 - 1.0) * disp;
                let bx = x as f32 + (qx - x as f32) * mosaic + dx;
                let by = y as f32 + (qy - y as f32) * mosaic + dy;
                let warped = src_view.sample_bilinear(bx, by, edge);
                pixels[y * w + x] = mix_premul(pixels[y * w + x], warped, mix);
            }
        }
        ctx.pool.release(src_copy);
        Ok(())
    }
}
