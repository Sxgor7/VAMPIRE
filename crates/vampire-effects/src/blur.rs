//! Category B: Blur and Focus effects (9 complete effects).

use crate::{EDGE_MODE_OPTIONS, EffectRenderCtx, VampireEffect};
use std::f32::consts::PI;
use vampire_core::color::{linear_to_srgb, luma, premul, srgb_to_linear, unpremul};
use vampire_core::filter::{bokeh_iris_blur, directional_blur_pass, fast_gaussian_blur};
use vampire_core::{EdgeMode, FrameSlice};
use vampire_params::{EffectManifest, FlatReader, ParamDef};

const CAT_BLUR: &str = "VAMPIRE Blur & Focus";
const QUALITY_OPTIONS: &[&str] = &["Fast (1-Pass)", "Medium (2-Pass)", "High (3-Pass Gauss)"];
const FOCUS_MODES: &[&str] = &["Linear Tilt-Shift", "Radial Iris"];

pub fn register(out: &mut Vec<Box<dyn VampireEffect>>) {
    out.push(Box::new(GaussianBlur));
    out.push(Box::new(DirectionalBlur));
    out.push(Box::new(RadialBlur));
    out.push(Box::new(ZoomBlur));
    out.push(Box::new(MotionBlur));
    out.push(Box::new(Defocus));
    out.push(Box::new(Bokeh));
    out.push(Box::new(LensBlur));
    out.push(Box::new(SelectiveFocus));
}

#[inline]
fn blend_premul(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

fn to_linear_buf(src: &[[f32; 4]], dst: &mut [[f32; 4]]) {
    for (s, d) in src.iter().zip(dst.iter_mut()) {
        let (rgb, a) = unpremul(*s);
        let lin = srgb_to_linear(rgb);
        *d = [lin[0] * a, lin[1] * a, lin[2] * a, a];
    }
}

fn from_linear_mix(orig: &mut [[f32; 4]], lin_res: &[[f32; 4]], preserve_alpha: bool, mix: f32) {
    for (o, lr) in orig.iter_mut().zip(lin_res.iter()) {
        let (lrgb, la) = unpremul(*lr);
        let srgb = linear_to_srgb(lrgb);
        let b = premul(srgb, if preserve_alpha { o[3] } else { la });
        *o = blend_premul(*o, b, mix);
    }
}

// ---------------------------------------------------------------------------
// 1. VAMPIRE Gaussian Blur
// ---------------------------------------------------------------------------

pub struct GaussianBlur;

static GAUSSIAN_BLUR_PARAMS: &[ParamDef] = &[
    ParamDef::slider("radius", "Radius", 14.0, 0.0, 300.0, 0.0, 120.0, 1),
    ParamDef::slider("aspect_x", "Direction X", 1.0, 0.0, 2.5, 0.0, 2.0, 2),
    ParamDef::slider("aspect_y", "Direction Y", 1.0, 0.0, 2.5, 0.0, 2.0, 2),
    ParamDef::popup("quality", "Quality", QUALITY_OPTIONS, 2),
    ParamDef::popup("edge_mode", "Edge Mode", EDGE_MODE_OPTIONS, 0),
    ParamDef::checkbox("linear_light", "Linear Light Blur", true),
    ParamDef::checkbox("preserve_alpha", "Preserve Alpha", false),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static GAUSSIAN_BLUR_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.blur.gaussian_blur",
    name: "VAMPIRE Gaussian Blur",
    category: CAT_BLUR,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Resolution-independent separable Gaussian blur with linear-light highlight preservation and directional XY control.",
    abi_version: 1,
    params: GAUSSIAN_BLUR_PARAMS,
};

impl VampireEffect for GaussianBlur {
    fn manifest(&self) -> &'static EffectManifest { &GAUSSIAN_BLUR_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let radius = ctx.frame.px(r.f32_clamped(14.0, 0.0, 600.0));
        let ax = r.f32_clamped(1.0, 0.0, 3.0);
        let ay = r.f32_clamped(1.0, 0.0, 3.0);
        let quality = (r.index(2).clamp(0, 2) + 1) as usize;
        let edge = EdgeMode::from_index(r.index(0));
        let linear_light = r.bool(true);
        let preserve_alpha = r.bool(false);
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || (radius * ax.max(ay)) <= 0.05 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut work = ctx.pool.acquire(w, h);
        if linear_light { to_linear_buf(pixels, &mut work.pixels); } else { work.pixels[..w*h].copy_from_slice(&pixels[..w*h]); }
        let mut blurred = ctx.pool.acquire(w, h);
        fast_gaussian_blur(FrameSlice::new(w, h, &work.pixels), &mut blurred.pixels, radius * ax, radius * ay, quality, edge, ctx.pool);

        if linear_light {
            from_linear_mix(pixels, &blurred.pixels, preserve_alpha, mix);
        } else {
            for (o, &b) in pixels.iter_mut().zip(blurred.pixels.iter()) {
                let mut b2 = b;
                if preserve_alpha { let (rgb, _) = unpremul(b2); b2 = premul(rgb, o[3]); }
                *o = blend_premul(*o, b2, mix);
            }
        }
        ctx.pool.release(work);
        ctx.pool.release(blurred);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 2. VAMPIRE Directional Blur
// ---------------------------------------------------------------------------

pub struct DirectionalBlur;

static DIRECTIONAL_BLUR_PARAMS: &[ParamDef] = &[
    ParamDef::slider("radius", "Blur Length", 24.0, 0.0, 300.0, 0.0, 150.0, 1),
    ParamDef::angle("direction", "Direction", 0.0),
    ParamDef::slider("quality", "Samples", 19.0, 5.0, 41.0, 7.0, 33.0, 0),
    ParamDef::popup("edge_mode", "Edge Mode", EDGE_MODE_OPTIONS, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static DIRECTIONAL_BLUR_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.blur.directional_blur",
    name: "VAMPIRE Directional Blur",
    category: CAT_BLUR,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Oriented linear motion-streak blur along any angle with Gaussian tap weighting.",
    abi_version: 1,
    params: DIRECTIONAL_BLUR_PARAMS,
};

impl VampireEffect for DirectionalBlur {
    fn manifest(&self) -> &'static EffectManifest { &DIRECTIONAL_BLUR_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let len_px = ctx.frame.px(r.f32_clamped(24.0, 0.0, 600.0));
        let angle = r.f32(0.0) * PI / 180.0;
        let taps = r.f32_clamped(19.0, 3.0, 45.0).round() as usize;
        let edge = EdgeMode::from_index(r.index(0));
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || len_px <= 0.1 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut work = ctx.pool.acquire(w, h);
        to_linear_buf(pixels, &mut work.pixels);
        let mut blurred = ctx.pool.acquire(w, h);
        directional_blur_pass(FrameSlice::new(w, h, &work.pixels), &mut blurred.pixels, angle, len_px, taps, edge);
        from_linear_mix(pixels, &blurred.pixels, false, mix);
        ctx.pool.release(work);
        ctx.pool.release(blurred);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 3. VAMPIRE Radial Blur (Spin)
// ---------------------------------------------------------------------------

pub struct RadialBlur;

static RADIAL_BLUR_PARAMS: &[ParamDef] = &[
    ParamDef::slider("amount", "Spin Amount", 12.0, -90.0, 90.0, -45.0, 45.0, 1),
    ParamDef::point("center", "Center Position", [0.5, 0.5]),
    ParamDef::slider("quality", "Quality Samples", 16.0, 5.0, 36.0, 8.0, 28.0, 0),
    ParamDef::slider("falloff", "Center Protect", 0.08, 0.0, 0.8, 0.0, 0.5, 2),
    ParamDef::popup("edge_mode", "Edge Mode", EDGE_MODE_OPTIONS, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static RADIAL_BLUR_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.blur.radial_blur",
    name: "VAMPIRE Radial Blur",
    category: CAT_BLUR,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Concentric rotational spin blur around an adjustable center pivot with smooth inner radius protection.",
    abi_version: 1,
    params: RADIAL_BLUR_PARAMS,
};

impl VampireEffect for RadialBlur {
    fn manifest(&self) -> &'static EffectManifest { &RADIAL_BLUR_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let max_deg = r.f32_clamped(12.0, -180.0, 180.0) * PI / 180.0;
        let center = r.point([ctx.frame.width as f32 * 0.5, ctx.frame.height as f32 * 0.5]);
        let samples = (r.f32_clamped(16.0, 3.0, 36.0).round() as usize).max(3);
        let falloff = r.f32_clamped(0.08, 0.0, 1.0);
        let edge = EdgeMode::from_index(r.index(0));
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || max_deg.abs() <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_lin = ctx.pool.acquire(w, h);
        to_linear_buf(pixels, &mut src_lin.pixels);
        let s_view = FrameSlice::new(w, h, &src_lin.pixels);
        let mut out_lin = ctx.pool.acquire(w, h);

        let min_dim = (w as f32).min(h as f32).max(1.0);
        let half = (samples / 2) as isize;
        let inv_n = 1.0 / (2 * half + 1) as f32;

        for y in 0..h {
            let dy = y as f32 - center[1];
            for x in 0..w {
                let dx = x as f32 - center[0];
                let r_norm = (dx * dx + dy * dy).sqrt() / min_dim;
                let weight_r = if falloff > 1e-4 { ((r_norm - falloff * 0.5) / (falloff + 0.15)).clamp(0.0, 1.0) } else { 1.0 };
                let step_ang = max_deg * weight_r / (2 * half).max(1) as f32;

                let mut acc = [0.0f32; 4];
                for k in -half..=half {
                    let a = k as f32 * step_ang;
                    let (sa, ca) = a.sin_cos();
                    let sx = center[0] + dx * ca - dy * sa;
                    let sy = center[1] + dx * sa + dy * ca;
                    let p = s_view.sample_bilinear(sx, sy, edge);
                    acc[0] += p[0]; acc[1] += p[1]; acc[2] += p[2]; acc[3] += p[3];
                }
                out_lin.pixels[y * w + x] = [acc[0] * inv_n, acc[1] * inv_n, acc[2] * inv_n, acc[3] * inv_n];
            }
        }
        from_linear_mix(pixels, &out_lin.pixels, false, mix);
        ctx.pool.release(src_lin);
        ctx.pool.release(out_lin);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 4. VAMPIRE Zoom Blur
// ---------------------------------------------------------------------------

pub struct ZoomBlur;

static ZOOM_BLUR_PARAMS: &[ParamDef] = &[
    ParamDef::slider("amount", "Zoom Amount", 25.0, -100.0, 100.0, 0.0, 80.0, 1),
    ParamDef::point("center", "Center Position", [0.5, 0.5]),
    ParamDef::slider("quality", "Quality Samples", 16.0, 4.0, 36.0, 8.0, 28.0, 0),
    ParamDef::slider("highlight_boost", "Highlight Streak Boost", 0.35, 0.0, 2.0, 0.0, 1.5, 2),
    ParamDef::popup("edge_mode", "Edge Mode", EDGE_MODE_OPTIONS, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static ZOOM_BLUR_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.blur.zoom_blur",
    name: "VAMPIRE Zoom Blur",
    category: CAT_BLUR,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Perspective radial zoom blur radiating from any focal center with optional bright-highlight weighting.",
    abi_version: 1,
    params: ZOOM_BLUR_PARAMS,
};

impl VampireEffect for ZoomBlur {
    fn manifest(&self) -> &'static EffectManifest { &ZOOM_BLUR_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let amount = r.f32_clamped(25.0, -100.0, 100.0) / 100.0;
        let center = r.point([ctx.frame.width as f32 * 0.5, ctx.frame.height as f32 * 0.5]);
        let samples = (r.f32_clamped(16.0, 4.0, 36.0).round() as usize).max(4);
        let boost = r.f32_clamped(0.35, 0.0, 3.0);
        let edge = EdgeMode::from_index(r.index(0));
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || amount.abs() <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_lin = ctx.pool.acquire(w, h);
        to_linear_buf(pixels, &mut src_lin.pixels);
        let s_view = FrameSlice::new(w, h, &src_lin.pixels);
        let mut out_lin = ctx.pool.acquire(w, h);

        let strength = amount * 0.35;
        for y in 0..h {
            let dy = y as f32 - center[1];
            for x in 0..w {
                let dx = x as f32 - center[0];
                let mut acc = [0.0f32; 4];
                let mut w_sum = 0.0f32;
                for k in 0..samples {
                    let t = k as f32 / (samples - 1).max(1) as f32;
                    let scale = 1.0 - strength * t;
                    let p = s_view.sample_bilinear(center[0] + dx * scale, center[1] + dy * scale, edge);
                    let weight = (1.0 - 0.65 * t) * (1.0 + luma([p[0], p[1], p[2]]) * boost);
                    acc[0] += p[0] * weight; acc[1] += p[1] * weight; acc[2] += p[2] * weight; acc[3] += p[3] * weight;
                    w_sum += weight;
                }
                let inv = 1.0 / w_sum.max(1e-5);
                out_lin.pixels[y * w + x] = [acc[0] * inv, acc[1] * inv, acc[2] * inv, acc[3] * inv];
            }
        }
        from_linear_mix(pixels, &out_lin.pixels, false, mix);
        ctx.pool.release(src_lin);
        ctx.pool.release(out_lin);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 5. VAMPIRE Motion Blur (ABI 2 temporal optical flow + shutter angle)
// ---------------------------------------------------------------------------

pub struct MotionBlur;

static MOTION_BLUR_PARAMS: &[ParamDef] = &[
    ParamDef::slider("shutter_angle", "Shutter Angle (deg)", 180.0, 0.0, 360.0, 0.0, 360.0, 0),
    ParamDef::slider("samples", "Samples", 11.0, 3.0, 25.0, 5.0, 19.0, 0),
    ParamDef::slider("sensitivity", "Temporal Sensitivity", 1.5, 0.0, 5.0, 0.0, 3.0, 2),
    ParamDef::slider("fallback_amount", "Fallback Directional Blur", 12.0, 0.0, 150.0, 0.0, 60.0, 1),
    ParamDef::angle("fallback_angle", "Fallback Angle", 0.0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static MOTION_BLUR_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.blur.motion_blur",
    name: "VAMPIRE Motion Blur",
    category: CAT_BLUR,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Shutter-angle optical motion blur combining ABI 2 temporal neighbor frames (prev/next) with local gradient-flow directional blurring.",
    abi_version: 2,
    params: MOTION_BLUR_PARAMS,
};

impl VampireEffect for MotionBlur {
    fn manifest(&self) -> &'static EffectManifest { &MOTION_BLUR_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let shutter = r.f32_clamped(180.0, 0.0, 360.0) / 360.0;
        let samples = (r.f32_clamped(11.0, 3.0, 25.0).round() as usize).max(3);
        let sensitivity = r.f32_clamped(1.5, 0.0, 8.0);
        let fallback_amt = ctx.frame.px(r.f32_clamped(12.0, 0.0, 300.0));
        let fallback_ang = r.f32(0.0) * PI / 180.0;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || shutter <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let len = w * h;
        let mut src_lin = ctx.pool.acquire(w, h);
        to_linear_buf(pixels, &mut src_lin.pixels);
        let cur_view = FrameSlice::new(w, h, &src_lin.pixels);
        let mut out_lin = ctx.pool.acquire(w, h);

        // If ABI 2 prev/next frames are available, blend shutter-weighted temporal samples +
        // gradient-derived local velocity streaking! Otherwise apply shutter-scaled directional blur.
        if ctx.prev.is_some() || ctx.next.is_some() {
            let (fb_s, fb_c) = fallback_ang.sin_cos();
            let half = (samples / 2).max(1) as isize;
            let inv_n = 1.0 / (2 * half + 1) as f32;
            for y in 0..h {
                for x in 0..w {
                    let i = y * w + x;
                    let cur_l = luma([pixels[i][0], pixels[i][1], pixels[i][2]]);
                    let prev_l = ctx.prev.map(|p| luma([p.pixels[i][0], p.pixels[i][1], p.pixels[i][2]])).unwrap_or(cur_l);
                    let next_l = ctx.next.map(|p| luma([p.pixels[i][0], p.pixels[i][1], p.pixels[i][2]])).unwrap_or(cur_l);
                    let motion_mag = ((cur_l - prev_l).abs() + (next_l - cur_l).abs()) * sensitivity;

                    let gx = cur_view.sample_luma(x as isize + 1, y as isize, EdgeMode::Clamp)
                        - cur_view.sample_luma(x as isize - 1, y as isize, EdgeMode::Clamp);
                    let gy = cur_view.sample_luma(x as isize, y as isize + 1, EdgeMode::Clamp)
                        - cur_view.sample_luma(x as isize, y as isize - 1, EdgeMode::Clamp);
                    let gnorm = (gx * gx + gy * gy).sqrt().max(1e-4);
                    let (vx, vy) = if motion_mag > 0.04 {
                        ((gx / gnorm) * (fallback_amt + motion_mag * 28.0 * ctx.frame.scale) * shutter,
                         (gy / gnorm) * (fallback_amt + motion_mag * 28.0 * ctx.frame.scale) * shutter)
                    } else {
                        (fb_c * fallback_amt * shutter, fb_s * fallback_amt * shutter)
                    };

                    let mut acc = [0.0f32; 4];
                    for k in -half..=half {
                        let t = k as f32 / half as f32;
                        let s = cur_view.sample_bilinear(x as f32 + vx * t, y as f32 + vy * t, EdgeMode::Clamp);
                        acc[0] += s[0]; acc[1] += s[1]; acc[2] += s[2]; acc[3] += s[3];
                    }
                    let mut blended = [acc[0] * inv_n, acc[1] * inv_n, acc[2] * inv_n, acc[3] * inv_n];
                    // Temporal shutter mix with neighboring frames
                    if let Some(pv) = ctx.prev {
                        let pl = srgb_to_linear(unpremul(pv.pixels[i]).0);
                        let tw = 0.22 * shutter;
                        blended[0] = blended[0] * (1.0 - tw) + pl[0] * pv.pixels[i][3] * tw;
                        blended[1] = blended[1] * (1.0 - tw) + pl[1] * pv.pixels[i][3] * tw;
                        blended[2] = blended[2] * (1.0 - tw) + pl[2] * pv.pixels[i][3] * tw;
                    }
                    if let Some(nv) = ctx.next {
                        let nl = srgb_to_linear(unpremul(nv.pixels[i]).0);
                        let tw = 0.22 * shutter;
                        blended[0] = blended[0] * (1.0 - tw) + nl[0] * nv.pixels[i][3] * tw;
                        blended[1] = blended[1] * (1.0 - tw) + nl[1] * nv.pixels[i][3] * tw;
                        blended[2] = blended[2] * (1.0 - tw) + nl[2] * nv.pixels[i][3] * tw;
                    }
                    out_lin.pixels[i] = blended;
                }
            }
        } else {
            directional_blur_pass(cur_view, &mut out_lin.pixels, fallback_ang, fallback_amt * shutter * 2.0, samples, EdgeMode::Clamp);
        }

        let _ = len;
        from_linear_mix(pixels, &out_lin.pixels, false, mix);
        ctx.pool.release(src_lin);
        ctx.pool.release(out_lin);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 6. VAMPIRE Defocus
// ---------------------------------------------------------------------------

pub struct Defocus;

static DEFOCUS_PARAMS: &[ParamDef] = &[
    ParamDef::slider("radius", "Defocus Radius", 14.0, 0.0, 120.0, 0.0, 60.0, 1),
    ParamDef::slider("highlight_thresh", "Highlight Threshold", 0.55, 0.0, 2.0, 0.1, 1.2, 2),
    ParamDef::slider("highlight_boost", "Highlight Boost", 1.2, 0.0, 5.0, 0.0, 3.0, 2),
    ParamDef::slider("quality", "Quality", 24.0, 12.0, 48.0, 16.0, 40.0, 0),
    ParamDef::popup("edge_mode", "Edge Mode", EDGE_MODE_OPTIONS, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static DEFOCUS_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.blur.defocus",
    name: "VAMPIRE Defocus",
    category: CAT_BLUR,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Circle-of-confusion optical lens defocus preserving crisp bright-spot disks rather than Gaussian smoothing.",
    abi_version: 1,
    params: DEFOCUS_PARAMS,
};

impl VampireEffect for Defocus {
    fn manifest(&self) -> &'static EffectManifest { &DEFOCUS_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let radius = ctx.frame.px(r.f32_clamped(14.0, 0.0, 240.0));
        let h_thresh = r.f32_clamped(0.55, 0.0, 3.0);
        let h_boost = r.f32_clamped(1.2, 0.0, 8.0);
        let quality = r.f32_clamped(24.0, 12.0, 48.0).round() as usize;
        let edge = EdgeMode::from_index(r.index(0));
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || radius <= 0.15 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_lin = ctx.pool.acquire(w, h);
        to_linear_buf(pixels, &mut src_lin.pixels);
        let mut out_lin = ctx.pool.acquire(w, h);
        bokeh_iris_blur(FrameSlice::new(w, h, &src_lin.pixels), &mut out_lin.pixels, radius, 0, 1.0, 0.0, quality, h_thresh, h_boost, edge);
        from_linear_mix(pixels, &out_lin.pixels, false, mix);
        ctx.pool.release(src_lin);
        ctx.pool.release(out_lin);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 7. VAMPIRE Bokeh
// ---------------------------------------------------------------------------

pub struct Bokeh;

static BOKEH_PARAMS: &[ParamDef] = &[
    ParamDef::slider("radius", "Bokeh Radius", 18.0, 0.0, 120.0, 0.0, 64.0, 1),
    ParamDef::slider("blades", "Aperture Blades", 6.0, 3.0, 12.0, 3.0, 10.0, 0),
    ParamDef::slider("roundness", "Blade Curvature", 0.15, 0.0, 1.0, 0.0, 1.0, 2),
    ParamDef::angle("rotation", "Iris Rotation", 0.0),
    ParamDef::slider("highlight_thresh", "Specular Threshold", 0.48, 0.0, 2.0, 0.1, 1.2, 2),
    ParamDef::slider("highlight_boost", "Specular Gain", 2.2, 0.0, 6.0, 0.0, 4.0, 2),
    ParamDef::slider("quality", "Samples", 28.0, 12.0, 48.0, 16.0, 44.0, 0),
    ParamDef::popup("edge_mode", "Edge Mode", EDGE_MODE_OPTIONS, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static BOKEH_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.blur.bokeh",
    name: "VAMPIRE Bokeh",
    category: CAT_BLUR,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Polygonal cinema-lens aperture bokeh with configurable blade count, curvature, rotation, and specular bloom.",
    abi_version: 1,
    params: BOKEH_PARAMS,
};

impl VampireEffect for Bokeh {
    fn manifest(&self) -> &'static EffectManifest { &BOKEH_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let radius = ctx.frame.px(r.f32_clamped(18.0, 0.0, 240.0));
        let blades = r.f32_clamped(6.0, 3.0, 12.0).round() as usize;
        let roundness = r.f32_clamped(0.15, 0.0, 1.0);
        let rot = r.f32(0.0) * PI / 180.0;
        let h_thresh = r.f32_clamped(0.48, 0.0, 3.0);
        let h_boost = r.f32_clamped(2.2, 0.0, 10.0);
        let quality = r.f32_clamped(28.0, 12.0, 48.0).round() as usize;
        let edge = EdgeMode::from_index(r.index(0));
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || radius <= 0.15 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_lin = ctx.pool.acquire(w, h);
        to_linear_buf(pixels, &mut src_lin.pixels);
        let mut out_lin = ctx.pool.acquire(w, h);
        bokeh_iris_blur(FrameSlice::new(w, h, &src_lin.pixels), &mut out_lin.pixels, radius, blades, roundness, rot, quality, h_thresh, h_boost, edge);
        from_linear_mix(pixels, &out_lin.pixels, false, mix);
        ctx.pool.release(src_lin);
        ctx.pool.release(out_lin);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 8. VAMPIRE Lens Blur
// ---------------------------------------------------------------------------

pub struct LensBlur;

static LENS_BLUR_PARAMS: &[ParamDef] = &[
    ParamDef::slider("radius", "Radius", 16.0, 0.0, 120.0, 0.0, 60.0, 1),
    ParamDef::slider("blades", "Iris Blades", 7.0, 3.0, 12.0, 3.0, 10.0, 0),
    ParamDef::slider("roundness", "Iris Roundness", 0.35, 0.0, 1.0, 0.0, 1.0, 2),
    ParamDef::slider("specular_thresh", "Specular Threshold", 0.60, 0.0, 2.0, 0.1, 1.2, 2),
    ParamDef::slider("specular_gain", "Specular Gain", 1.5, 0.0, 5.0, 0.0, 3.0, 2),
    ParamDef::slider("chroma_fringe", "Chromatic Fringe", 0.25, 0.0, 1.5, 0.0, 1.0, 2),
    ParamDef::slider("quality", "Quality", 24.0, 12.0, 48.0, 16.0, 40.0, 0),
    ParamDef::popup("edge_mode", "Edge Mode", EDGE_MODE_OPTIONS, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static LENS_BLUR_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.blur.lens_blur",
    name: "VAMPIRE Lens Blur",
    category: CAT_BLUR,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Physically motivated camera lens blur with iris geometry, specular highlight bloom, and subtle longitudinal chromatic fringing.",
    abi_version: 1,
    params: LENS_BLUR_PARAMS,
};

impl VampireEffect for LensBlur {
    fn manifest(&self) -> &'static EffectManifest { &LENS_BLUR_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let radius = ctx.frame.px(r.f32_clamped(16.0, 0.0, 240.0));
        let blades = r.f32_clamped(7.0, 3.0, 12.0).round() as usize;
        let roundness = r.f32_clamped(0.35, 0.0, 1.0);
        let thresh = r.f32_clamped(0.60, 0.0, 3.0);
        let gain = r.f32_clamped(1.5, 0.0, 8.0);
        let fringe = r.f32_clamped(0.25, 0.0, 2.0);
        let quality = r.f32_clamped(24.0, 12.0, 48.0).round() as usize;
        let edge = EdgeMode::from_index(r.index(0));
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || radius <= 0.15 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let mut src_lin = ctx.pool.acquire(w, h);
        to_linear_buf(pixels, &mut src_lin.pixels);
        let mut out_lin = ctx.pool.acquire(w, h);
        bokeh_iris_blur(FrameSlice::new(w, h, &src_lin.pixels), &mut out_lin.pixels, radius, blades, roundness, 0.0, quality, thresh, gain, edge);

        if fringe > 0.02 {
            // Subtle longitudinal chromatic dispersion on red/blue channels across blurred highlights
            let mut wide_lin = ctx.pool.acquire(w, h);
            fast_gaussian_blur(FrameSlice::new(w, h, &out_lin.pixels), &mut wide_lin.pixels, radius * 0.25 * fringe, radius * 0.25 * fringe, 1, edge, ctx.pool);
            for (o, &wpx) in out_lin.pixels.iter_mut().zip(wide_lin.pixels.iter()) {
                o[0] = o[0] * (1.0 - 0.18 * fringe) + wpx[0] * 0.18 * fringe;
                o[2] = o[2] * (1.0 - 0.22 * fringe) + wpx[2] * 0.22 * fringe;
            }
            ctx.pool.release(wide_lin);
        }

        from_linear_mix(pixels, &out_lin.pixels, false, mix);
        ctx.pool.release(src_lin);
        ctx.pool.release(out_lin);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 9. VAMPIRE Selective Focus
// ---------------------------------------------------------------------------

pub struct SelectiveFocus;

static SELECTIVE_FOCUS_PARAMS: &[ParamDef] = &[
    ParamDef::popup("mode", "Focus Mask Mode", FOCUS_MODES, 1),
    ParamDef::point("center", "Focal Point", [0.5, 0.5]),
    ParamDef::slider("focal_size", "In-Focus Size", 0.35, 0.02, 1.0, 0.05, 0.8, 2),
    ParamDef::slider("softness", "Transition Softness", 0.28, 0.02, 1.0, 0.05, 0.7, 2),
    ParamDef::angle("tilt_angle", "Tilt-Shift Angle", 0.0),
    ParamDef::slider("blur_radius", "Blur Radius", 16.0, 0.0, 150.0, 0.0, 80.0, 1),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static SELECTIVE_FOCUS_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.blur.selective_focus",
    name: "VAMPIRE Selective Focus",
    category: CAT_BLUR,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Tilt-shift miniature band or radial elliptical rack-focus with smooth depth falloff.",
    abi_version: 1,
    params: SELECTIVE_FOCUS_PARAMS,
};

impl VampireEffect for SelectiveFocus {
    fn manifest(&self) -> &'static EffectManifest { &SELECTIVE_FOCUS_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let mode = r.index(1);
        let center = r.point([ctx.frame.width as f32 * 0.5, ctx.frame.height as f32 * 0.5]);
        let focal_size = r.f32_clamped(0.35, 0.01, 1.5);
        let softness = r.f32_clamped(0.28, 0.02, 1.5);
        let tilt = r.f32(0.0) * PI / 180.0;
        let radius = ctx.frame.px(r.f32_clamped(16.0, 0.0, 300.0));
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || radius <= 0.1 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let wf = w.max(1) as f32;
        let hf = h.max(1) as f32;
        let mut src_lin = ctx.pool.acquire(w, h);
        to_linear_buf(pixels, &mut src_lin.pixels);
        let mut blur_lin = ctx.pool.acquire(w, h);
        fast_gaussian_blur(FrameSlice::new(w, h, &src_lin.pixels), &mut blur_lin.pixels, radius, radius, 2, EdgeMode::Clamp, ctx.pool);

        let (sa, ca) = tilt.sin_cos();
        for y in 0..h {
            let dy = (y as f32 - center[1]) / hf;
            for x in 0..w {
                let dx = (x as f32 - center[0]) / wf;
                let dist = if mode == 0 {
                    (-dx * sa + dy * ca).abs()
                } else {
                    (dx * dx + dy * dy).sqrt()
                };
                let t = ((dist - focal_size * 0.5) / softness.max(0.02)).clamp(0.0, 1.0);
                let blur_mask = t * t * (3.0 - 2.0 * t) * mix;
                let i = y * w + x;
                let (b_rgb, ba) = unpremul(blur_lin.pixels[i]);
                let b_srgb = premul(linear_to_srgb(b_rgb), ba);
                pixels[i] = blend_premul(pixels[i], b_srgb, blur_mask);
            }
        }
        ctx.pool.release(src_lin);
        ctx.pool.release(blur_lin);
        Ok(())
    }
}
