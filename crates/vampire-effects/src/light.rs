//! Category A: Light and Glow effects (10 complete effects).

use crate::{BLEND_MODE_OPTIONS, EffectRenderCtx, VampireEffect};
use std::f32::consts::{PI, TAU};
use vampire_core::color::{
    adjust_saturation, composite_optical_premul, linear_to_srgb, luma, premul, srgb_to_linear,
    unpremul,
};
use vampire_core::filter::{
    directional_blur_pass, fast_exp_neg, fast_gaussian_blur, multi_scale_glow_pyramid,
    polygon_iris_factor, sobel_grad,
};
use vampire_core::noise::{fbm_3d, value_noise_2d};
use vampire_core::{BlendMode, EdgeMode, FrameSlice};
use vampire_params::{EffectManifest, FlatReader, ParamDef};

const CAT_LIGHT: &str = "VAMPIRE Light & Glow";
const SHOW_OPTIONS: &[&str] = &["Result", "Threshold Only", "Glow Only"];

pub fn register(out: &mut Vec<Box<dyn VampireEffect>>) {
    out.push(Box::new(AdvancedGlow));
    out.push(Box::new(CinematicBloom));
    out.push(Box::new(NeonGlow));
    out.push(Box::new(LightRays));
    out.push(Box::new(LightLeaks));
    out.push(Box::new(LensFlare));
    out.push(Box::new(Streaks));
    out.push(Box::new(Glare));
    out.push(Box::new(Starburst));
    out.push(Box::new(SoftLight));
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Shared perceptual soft-knee highlight extraction into linear-light energy buffer.
fn extract_threshold_energy(
    pixels: &[[f32; 4]],
    dst: &mut [[f32; 4]],
    threshold: f32,
    knee: f32,
    saturation: f32,
    tint_lin: [f32; 3],
) {
    let k = knee.max(1e-4);
    for (src_px, out_px) in pixels.iter().zip(dst.iter_mut()) {
        let (rgb, a) = unpremul(*src_px);
        if a <= 1e-6 {
            *out_px = [0.0; 4];
            continue;
        }
        let srgb_peak = rgb[0].max(rgb[1]).max(rgb[2]);
        let metric = 0.60 * luma(rgb) + 0.40 * srgb_peak;
        let soft = (metric - threshold + k).clamp(0.0, 2.0 * k);
        let mask = if metric > threshold + k {
            (metric - threshold).max(0.0)
        } else {
            (soft * soft) / (4.0 * k)
        };
        let lin = srgb_to_linear(rgb);
        let gain = if metric > 1e-6 { (mask / metric) * a * 1.45 } else { 0.0 };
        let sat = adjust_saturation([lin[0] * gain, lin[1] * gain, lin[2] * gain], saturation);
        *out_px = [
            sat[0] * tint_lin[0],
            sat[1] * tint_lin[1],
            sat[2] * tint_lin[2],
            (mask * a).clamp(0.0, 1.0),
        ];
    }
}

// ---------------------------------------------------------------------------
// 1. VAMPIRE Advanced Glow
// ---------------------------------------------------------------------------

pub struct AdvancedGlow;

static ADVANCED_GLOW_PARAMS: &[ParamDef] = &[
    ParamDef::slider("threshold", "Threshold", 0.38, 0.0, 2.0, 0.0, 1.2, 2),
    ParamDef::slider("intensity", "Intensity", 1.85, 0.0, 10.0, 0.0, 5.0, 2),
    ParamDef::slider("radius", "Radius", 44.0, 0.0, 300.0, 0.0, 150.0, 1),
    ParamDef::slider("spread", "Spread", 1.20, 0.05, 2.5, 0.1, 2.0, 2),
    ParamDef::slider("width_x", "Width X", 1.0, 0.0, 4.0, 0.0, 2.0, 2),
    ParamDef::slider("width_y", "Width Y", 1.0, 0.0, 4.0, 0.0, 2.0, 2),
    ParamDef::slider("width_r", "Width Red", 1.0, 0.25, 2.5, 0.25, 2.0, 2),
    ParamDef::slider("width_g", "Width Green", 1.15, 0.25, 2.5, 0.25, 2.0, 2),
    ParamDef::slider("width_b", "Width Blue", 1.35, 0.25, 2.5, 0.25, 2.0, 2),
    ParamDef::color("color", "Glow Color", [1.0, 0.96, 0.90, 1.0]),
    ParamDef::slider("saturation", "Saturation", 1.15, 0.0, 3.0, 0.0, 2.0, 2),
    ParamDef::popup("blend_mode", "Blend Mode", BLEND_MODE_OPTIONS, 1),
    ParamDef::popup("show", "Show", SHOW_OPTIONS, 0),
    ParamDef::slider("affect_alpha", "Affect Alpha", 100.0, 0.0, 100.0, 0.0, 100.0, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static ADVANCED_GLOW_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.light.advanced_glow",
    name: "VAMPIRE Advanced Glow",
    category: CAT_LIGHT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Multi-scale HDR luminance glow with independent XY anamorphic stretch and chromatic RGB falloff.",
    abi_version: 1,
    params: ADVANCED_GLOW_PARAMS,
};

impl VampireEffect for AdvancedGlow {
    fn manifest(&self) -> &'static EffectManifest { &ADVANCED_GLOW_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let threshold = r.f32_clamped(0.38, 0.0, 4.0);
        let intensity = r.f32_clamped(1.85, 0.0, 20.0);
        let radius = ctx.frame.px(r.f32_clamped(44.0, 0.0, 600.0));
        let spread = r.f32_clamped(1.20, 0.05, 2.5);
        let width_x = r.f32_clamped(1.0, 0.0, 4.0);
        let width_y = r.f32_clamped(1.0, 0.0, 4.0);
        let width_r = r.f32_clamped(1.0, 0.25, 2.5);
        let width_g = r.f32_clamped(1.15, 0.25, 2.5);
        let width_b = r.f32_clamped(1.35, 0.25, 2.5);
        let color = r.color([1.0, 0.96, 0.9, 1.0]);
        let saturation = r.f32_clamped(1.15, 0.0, 3.0);
        let blend = BlendMode::from_index(r.index(1));
        let show = r.index(0);
        let affect_alpha = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let len = w * h;
        let tint_lin = srgb_to_linear([color[0], color[1], color[2]]);
        let mut energy = ctx.pool.acquire(w, h);
        extract_threshold_energy(pixels, &mut energy.pixels, threshold, 0.14, saturation, tint_lin);

        if show == 1 {
            for i in 0..len {
                let srgb = linear_to_srgb([energy.pixels[i][0], energy.pixels[i][1], energy.pixels[i][2]]);
                pixels[i] = premul(srgb, pixels[i][3].max(energy.pixels[i][3]));
            }
            ctx.pool.release(energy);
            return Ok(());
        }

        let mut glow_buf = ctx.pool.acquire(w, h);
        multi_scale_glow_pyramid(
            FrameSlice::new(w, h, &energy.pixels),
            radius, [width_x, width_y], spread, [width_r, width_g, width_b],
            &mut glow_buf.pixels, ctx.pool,
        );

        for i in 0..len {
            let fx = [glow_buf.pixels[i][0] * intensity, glow_buf.pixels[i][1] * intensity, glow_buf.pixels[i][2] * intensity];
            if show == 2 {
                let ga = luma(fx).clamp(0.0, 1.0);
                pixels[i] = premul(linear_to_srgb(fx), ga.max(pixels[i][3] * (1.0 - affect_alpha)));
            } else {
                pixels[i] = composite_optical_premul(pixels[i], fx, blend, affect_alpha, mix);
            }
        }
        ctx.pool.release(energy);
        ctx.pool.release(glow_buf);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 2. VAMPIRE Cinematic Bloom
// ---------------------------------------------------------------------------

pub struct CinematicBloom;

static CINEMATIC_BLOOM_PARAMS: &[ParamDef] = &[
    ParamDef::slider("threshold", "Threshold", 0.40, 0.0, 2.0, 0.0, 1.2, 2),
    ParamDef::slider("knee", "Soft Knee", 0.45, 0.02, 1.0, 0.05, 0.9, 2),
    ParamDef::slider("intensity", "Intensity", 1.45, 0.0, 8.0, 0.0, 4.0, 2),
    ParamDef::slider("radius", "Bloom Radius", 64.0, 0.0, 300.0, 0.0, 160.0, 1),
    ParamDef::color("tint", "Tint Color", [1.0, 0.92, 0.85, 1.0]),
    ParamDef::slider("warmth", "Warm/Cool Shift", 0.15, -1.0, 1.0, -1.0, 1.0, 2),
    ParamDef::slider("anamorphic", "Anamorphic Stretch", 1.25, 0.25, 3.0, 0.5, 2.5, 2),
    ParamDef::slider("affect_alpha", "Affect Alpha", 100.0, 0.0, 100.0, 0.0, 100.0, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static CINEMATIC_BLOOM_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.light.cinematic_bloom",
    name: "VAMPIRE Cinematic Bloom",
    category: CAT_LIGHT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Silky cascaded HDR optical bloom with filmic soft knee, warmth color shift, and optional anamorphic stretch.",
    abi_version: 1,
    params: CINEMATIC_BLOOM_PARAMS,
};

impl VampireEffect for CinematicBloom {
    fn manifest(&self) -> &'static EffectManifest { &CINEMATIC_BLOOM_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let threshold = r.f32_clamped(0.40, 0.0, 3.0);
        let knee = r.f32_clamped(0.45, 0.02, 1.5);
        let intensity = r.f32_clamped(1.45, 0.0, 12.0);
        let radius = ctx.frame.px(r.f32_clamped(64.0, 0.0, 600.0));
        let tint = r.color([1.0, 0.92, 0.85, 1.0]);
        let warmth = r.f32_clamped(0.15, -1.0, 1.0);
        let anamorphic = r.f32_clamped(1.25, 0.25, 4.0);
        let affect_alpha = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let len = w * h;
        let mut tint_lin = srgb_to_linear([tint[0], tint[1], tint[2]]);
        tint_lin[0] *= (1.0 + 0.35 * warmth).max(0.2);
        tint_lin[2] *= (1.0 - 0.35 * warmth).max(0.2);

        let mut energy = ctx.pool.acquire(w, h);
        extract_threshold_energy(pixels, &mut energy.pixels, threshold, knee, 1.15, tint_lin);

        let mut bloom = ctx.pool.acquire(w, h);
        multi_scale_glow_pyramid(
            FrameSlice::new(w, h, &energy.pixels),
            radius, [anamorphic, 1.0 / anamorphic.sqrt()], 1.45, [1.1, 1.0, 0.95],
            &mut bloom.pixels, ctx.pool,
        );

        for i in 0..len {
            let fx = [bloom.pixels[i][0] * intensity, bloom.pixels[i][1] * intensity, bloom.pixels[i][2] * intensity];
            pixels[i] = composite_optical_premul(pixels[i], fx, BlendMode::Screen, affect_alpha, mix);
        }
        ctx.pool.release(energy);
        ctx.pool.release(bloom);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 3. VAMPIRE Neon Glow
// ---------------------------------------------------------------------------

pub struct NeonGlow;

static NEON_GLOW_PARAMS: &[ParamDef] = &[
    ParamDef::slider("threshold", "Threshold", 0.35, 0.0, 2.0, 0.0, 1.2, 2),
    ParamDef::slider("intensity", "Intensity", 2.1, 0.0, 10.0, 0.0, 5.0, 2),
    ParamDef::slider("radius", "Outer Radius", 40.0, 0.0, 250.0, 0.0, 120.0, 1),
    ParamDef::slider("edge_boost", "Edge Neon Boost", 1.2, 0.0, 4.0, 0.0, 3.0, 2),
    ParamDef::color("primary_color", "Core Neon Color", [1.0, 0.16, 0.58, 1.0]),
    ParamDef::color("fringe_color", "Outer Fringe Color", [0.28, 0.45, 1.0, 1.0]),
    ParamDef::slider("saturation", "Saturation", 1.35, 0.0, 3.0, 0.0, 2.0, 2),
    ParamDef::popup("blend_mode", "Blend Mode", BLEND_MODE_OPTIONS, 2),
    ParamDef::slider("affect_alpha", "Affect Alpha", 100.0, 0.0, 100.0, 0.0, 100.0, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static NEON_GLOW_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.light.neon_glow",
    name: "VAMPIRE Neon Glow",
    category: CAT_LIGHT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Dual-stage electric neon tube glow combining Sobel edge accentuation with two-tone inner/outer color bloom.",
    abi_version: 1,
    params: NEON_GLOW_PARAMS,
};

impl VampireEffect for NeonGlow {
    fn manifest(&self) -> &'static EffectManifest { &NEON_GLOW_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let threshold = r.f32_clamped(0.35, 0.0, 3.0);
        let intensity = r.f32_clamped(2.1, 0.0, 15.0);
        let radius = ctx.frame.px(r.f32_clamped(40.0, 0.0, 500.0));
        let edge_boost = r.f32_clamped(1.2, 0.0, 6.0);
        let c1 = r.color([1.0, 0.16, 0.58, 1.0]);
        let c2 = r.color([0.28, 0.45, 1.0, 1.0]);
        let sat = r.f32_clamped(1.35, 0.0, 3.0);
        let blend = BlendMode::from_index(r.index(2));
        let affect_alpha = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let len = w * h;
        let c1_lin = srgb_to_linear([c1[0], c1[1], c1[2]]);
        let c2_lin = srgb_to_linear([c2[0], c2[1], c2[2]]);

        let mut src_copy = ctx.pool.acquire(w, h);
        src_copy.pixels[..len].copy_from_slice(&pixels[..len]);
        let src_view = FrameSlice::new(w, h, &src_copy.pixels);

        let mut energy_inner = ctx.pool.acquire(w, h);
        let mut energy_outer = ctx.pool.acquire(w, h);

        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let (rgb, a) = unpremul(src_copy.pixels[i]);
                let grad = if edge_boost > 0.01 { sobel_grad(src_view, x as isize, y as isize, EdgeMode::Clamp)[2] } else { 0.0 };
                let peak = rgb[0].max(rgb[1]).max(rgb[2]);
                let base_m = (0.55 * luma(rgb) + 0.45 * peak - threshold).max(0.0);
                let edge_m = (grad * edge_boost * 0.55).min(2.0);
                let e = (base_m + edge_m) * a.max(if edge_m > 0.02 { 0.65 } else { 0.0 });
                let s_rgb = adjust_saturation(srgb_to_linear(rgb), sat);
                let m = e.max(0.0);
                energy_inner.pixels[i] = [
                    (s_rgb[0] * 0.4 + c1_lin[0] * 0.85) * m,
                    (s_rgb[1] * 0.4 + c1_lin[1] * 0.85) * m,
                    (s_rgb[2] * 0.4 + c1_lin[2] * 0.85) * m,
                    m.clamp(0.0, 1.0),
                ];
                energy_outer.pixels[i] = [c2_lin[0] * m, c2_lin[1] * m, c2_lin[2] * m, m.clamp(0.0, 1.0)];
            }
        }

        let mut inner_blur = ctx.pool.acquire(w, h);
        let mut outer_blur = ctx.pool.acquire(w, h);
        fast_gaussian_blur(FrameSlice::new(w, h, &energy_inner.pixels), &mut inner_blur.pixels, (radius * 0.16).max(1.0), (radius * 0.16).max(1.0), 2, EdgeMode::Transparent, ctx.pool);
        multi_scale_glow_pyramid(FrameSlice::new(w, h, &energy_outer.pixels), radius, [1.0, 1.0], 1.35, [1.0, 1.05, 1.15], &mut outer_blur.pixels, ctx.pool);

        for i in 0..len {
            let fx = [
                (inner_blur.pixels[i][0] * 1.1 + outer_blur.pixels[i][0] * 0.95) * intensity,
                (inner_blur.pixels[i][1] * 1.1 + outer_blur.pixels[i][1] * 0.95) * intensity,
                (inner_blur.pixels[i][2] * 1.1 + outer_blur.pixels[i][2] * 0.95) * intensity,
            ];
            pixels[i] = composite_optical_premul(pixels[i], fx, blend, affect_alpha, mix);
        }

        ctx.pool.release(src_copy);
        ctx.pool.release(energy_inner);
        ctx.pool.release(energy_outer);
        ctx.pool.release(inner_blur);
        ctx.pool.release(outer_blur);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 4. VAMPIRE Light Rays
// ---------------------------------------------------------------------------

pub struct LightRays;

static LIGHT_RAYS_PARAMS: &[ParamDef] = &[
    ParamDef::point("center", "Ray Source", [0.35, 0.30]),
    ParamDef::slider("threshold", "Threshold", 0.38, 0.0, 2.0, 0.0, 1.2, 2),
    ParamDef::slider("length", "Ray Length (%)", 65.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("brightness", "Brightness", 1.65, 0.0, 8.0, 0.0, 4.0, 2),
    ParamDef::slider("decay", "Decay", 0.92, 0.5, 0.99, 0.7, 0.99, 3),
    ParamDef::slider("samples", "Quality Samples", 24.0, 8.0, 48.0, 12.0, 40.0, 0),
    ParamDef::color("color", "Ray Color", [1.0, 0.92, 0.80, 1.0]),
    ParamDef::popup("blend_mode", "Blend Mode", BLEND_MODE_OPTIONS, 1),
    ParamDef::slider("affect_alpha", "Affect Alpha", 100.0, 0.0, 100.0, 0.0, 100.0, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static LIGHT_RAYS_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.light.light_rays",
    name: "VAMPIRE Light Rays",
    category: CAT_LIGHT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Volumetric radial crepuscular light shafts streaming outward from bright highlights relative to a movable ray center.",
    abi_version: 1,
    params: LIGHT_RAYS_PARAMS,
};

impl VampireEffect for LightRays {
    fn manifest(&self) -> &'static EffectManifest { &LIGHT_RAYS_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let center = r.point([ctx.frame.width as f32 * 0.35, ctx.frame.height as f32 * 0.30]);
        let threshold = r.f32_clamped(0.38, 0.0, 3.0);
        let length = r.f32_clamped(65.0, 0.0, 100.0) / 100.0;
        let brightness = r.f32_clamped(1.65, 0.0, 12.0);
        let decay = r.f32_clamped(0.92, 0.4, 0.995);
        let samples = r.f32_clamped(24.0, 4.0, 48.0).round() as usize;
        let color = r.color([1.0, 0.92, 0.80, 1.0]);
        let blend = BlendMode::from_index(r.index(1));
        let affect_alpha = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || length <= 1e-4 || brightness <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let tint_lin = srgb_to_linear([color[0], color[1], color[2]]);
        let mut energy = ctx.pool.acquire(w, h);
        extract_threshold_energy(pixels, &mut energy.pixels, threshold, 0.12, 1.05, tint_lin);
        let e_view = FrameSlice::new(w, h, &energy.pixels);

        let inv_n = 1.0 / samples as f32;
        let step_scale = length * 0.85 * inv_n;

        for y in 0..h {
            let fy = y as f32;
            for x in 0..w {
                let fx = x as f32;
                let dx = (fx - center[0]) * step_scale;
                let dy = (fy - center[1]) * step_scale;
                let mut sx = fx;
                let mut sy = fy;
                let mut illum_decay = 1.0f32;
                let mut acc = [0.0f32; 3];
                for _ in 0..samples {
                    sx -= dx;
                    sy -= dy;
                    let s = e_view.sample_bilinear(sx, sy, EdgeMode::Transparent);
                    acc[0] += s[0] * illum_decay;
                    acc[1] += s[1] * illum_decay;
                    acc[2] += s[2] * illum_decay;
                    illum_decay *= decay;
                }
                let scale = brightness * inv_n * 1.4;
                let fx_rgb = [acc[0] * scale, acc[1] * scale, acc[2] * scale];
                let idx = y * w + x;
                pixels[idx] = composite_optical_premul(pixels[idx], fx_rgb, blend, affect_alpha, mix);
            }
        }
        ctx.pool.release(energy);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 5. VAMPIRE Light Leaks
// ---------------------------------------------------------------------------

pub struct LightLeaks;

static LIGHT_LEAKS_PARAMS: &[ParamDef] = &[
    ParamDef::slider("intensity", "Intensity", 1.15, 0.0, 5.0, 0.0, 3.0, 2),
    ParamDef::slider("scale", "Leak Scale", 1.2, 0.25, 4.0, 0.3, 3.0, 2),
    ParamDef::angle("angle", "Orientation", 28.0),
    ParamDef::color("color_a", "Primary Warm Color", [1.0, 0.36, 0.12, 1.0]),
    ParamDef::color("color_b", "Secondary Accent Color", [0.85, 0.16, 0.65, 1.0]),
    ParamDef::slider("speed", "Drift Speed", 0.6, 0.0, 5.0, 0.0, 3.0, 2),
    ParamDef::slider("seed", "Pattern Seed", 77.0, 0.0, 10000.0, 0.0, 1000.0, 0),
    ParamDef::popup("blend_mode", "Blend Mode", BLEND_MODE_OPTIONS, 1),
    ParamDef::slider("affect_alpha", "Affect Alpha", 60.0, 0.0, 100.0, 0.0, 100.0, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static LIGHT_LEAKS_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.light.light_leaks",
    name: "VAMPIRE Light Leaks",
    category: CAT_LIGHT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Organic camera-gate film light leak synthesis with dual chromatic clouds and smooth drifting animation.",
    abi_version: 1,
    params: LIGHT_LEAKS_PARAMS,
};

impl VampireEffect for LightLeaks {
    fn manifest(&self) -> &'static EffectManifest { &LIGHT_LEAKS_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let intensity = r.f32_clamped(1.15, 0.0, 8.0);
        let leak_scale = r.f32_clamped(1.2, 0.2, 5.0);
        let angle = r.f32(28.0) * PI / 180.0;
        let ca = r.color([1.0, 0.36, 0.12, 1.0]);
        let cb = r.color([0.85, 0.16, 0.65, 1.0]);
        let speed = r.f32_clamped(0.6, 0.0, 10.0);
        let seed = r.f32_clamped(77.0, 0.0, 100000.0).round() as u32;
        let blend = BlendMode::from_index(r.index(1));
        let affect_alpha = r.f32_clamped(60.0, 0.0, 100.0) / 100.0;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || intensity <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let wf = w.max(1) as f32;
        let hf = h.max(1) as f32;
        let ca_lin = srgb_to_linear([ca[0], ca[1], ca[2]]);
        let cb_lin = srgb_to_linear([cb[0], cb[1], cb[2]]);
        let (sin_a, cos_a) = angle.sin_cos();
        let t_phase = ctx.frame.time as f32 * speed;

        for y in 0..h {
            let ny = y as f32 / hf - 0.5;
            for x in 0..w {
                let nx = x as f32 / wf - 0.5;
                let rx = (nx * cos_a + ny * sin_a) / leak_scale;
                let ry = (-nx * sin_a + ny * cos_a) / leak_scale;

                // Dual anisotropic lobes hugging edges + swirling FBM organic modulation
                let lobe1 = fast_exp_neg(((rx + 0.36).powi(2) * 3.8 + (ry * 0.7).powi(2) * 2.2) * 1.4);
                let lobe2 = fast_exp_neg(((rx - 0.42).powi(2) * 4.5 + (ry + 0.2).powi(2) * 3.0) * 1.6);
                let swirl = 0.5 + 0.5 * fbm_3d(rx * 2.1, ry * 1.4, t_phase * 0.45, 3, seed);
                let w1 = lobe1 * (0.35 + 1.15 * swirl);
                let w2 = lobe2 * (0.35 + 1.15 * (1.0 - swirl));

                let fx = [
                    (ca_lin[0] * w1 + cb_lin[0] * w2) * intensity,
                    (ca_lin[1] * w1 + cb_lin[1] * w2) * intensity,
                    (ca_lin[2] * w1 + cb_lin[2] * w2) * intensity,
                ];
                let idx = y * w + x;
                pixels[idx] = composite_optical_premul(pixels[idx], fx, blend, affect_alpha, mix);
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 6. VAMPIRE Lens Flare (refined polygonal aperture ghosts + fast_exp_neg)
// ---------------------------------------------------------------------------

pub struct LensFlare;

static LENS_FLARE_PARAMS: &[ParamDef] = &[
    ParamDef::point("position", "Hotspot Position", [0.32, 0.34]),
    ParamDef::point("pivot", "Optical Pivot", [0.5, 0.5]),
    ParamDef::slider("intensity", "Intensity", 1.45, 0.0, 8.0, 0.0, 4.0, 2),
    ParamDef::slider("size", "Size", 1.0, 0.1, 4.0, 0.2, 2.5, 2),
    ParamDef::slider("brightness", "Brightness", 1.0, 0.0, 5.0, 0.0, 2.5, 2),
    ParamDef::color("color", "Flare Color", [1.0, 0.78, 0.52, 1.0]),
    ParamDef::angle("rotation", "Rotation", 0.0),
    ParamDef::slider("chromatic", "Chromatic Aberration", 0.55, 0.0, 2.5, 0.0, 1.5, 2),
    ParamDef::slider("anamorphic", "Anamorphic Streak", 0.85, 0.0, 3.0, 0.0, 2.0, 2),
    ParamDef::slider("ghosts", "Ghost Elements", 6.0, 0.0, 12.0, 0.0, 10.0, 0),
    ParamDef::popup("blend_mode", "Blend Mode", BLEND_MODE_OPTIONS, 1),
    ParamDef::slider("affect_alpha", "Affect Alpha", 100.0, 0.0, 100.0, 0.0, 100.0, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static LENS_FLARE_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.light.lens_flare",
    name: "VAMPIRE Lens Flare",
    category: CAT_LIGHT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Procedural multi-element optical lens flare with core starburst, anamorphic streak, diffraction halo, and crisp hexagonal aperture ghosts.",
    abi_version: 1,
    params: LENS_FLARE_PARAMS,
};

impl VampireEffect for LensFlare {
    fn manifest(&self) -> &'static EffectManifest { &LENS_FLARE_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let hotspot_px = r.point([ctx.frame.width as f32 * 0.32, ctx.frame.height as f32 * 0.34]);
        let pivot_px = r.point([ctx.frame.width as f32 * 0.5, ctx.frame.height as f32 * 0.5]);
        let intensity = r.f32_clamped(1.45, 0.0, 12.0);
        let size = r.f32_clamped(1.0, 0.05, 6.0);
        let brightness = r.f32_clamped(1.0, 0.0, 8.0);
        let color = r.color([1.0, 0.78, 0.52, 1.0]);
        let rot_rad = r.f32(0.0) * PI / 180.0;
        let chroma = r.f32_clamped(0.55, 0.0, 3.0);
        let anamorphic = r.f32_clamped(0.85, 0.0, 4.0);
        let ghost_count = r.f32_clamped(6.0, 0.0, 12.0).round() as usize;
        let blend = BlendMode::from_index(r.index(1));
        let affect_alpha = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || intensity * brightness <= 1e-5 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        if w == 0 || h == 0 { return Ok(()); }
        let min_dim = (w as f32).min(h as f32).max(1.0);
        let hx = hotspot_px[0] / min_dim;
        let hy = hotspot_px[1] / min_dim;
        let px = pivot_px[0] / min_dim;
        let py = pivot_px[1] / min_dim;
        let dx_axis = hx - px;
        let dy_axis = hy - py;
        let base_lin = srgb_to_linear([color[0], color[1], color[2]]);
        let master = intensity * brightness;
        let inv_size = 1.0 / size.max(0.05);
        let (sin_r, cos_r) = rot_rad.sin_cos();

        struct GhostSpec { cx: f32, cy: f32, rad: f32, max_r2: f32, ring_w: f32, tint: [f32; 3] }
        let mut ghosts = Vec::with_capacity(ghost_count);
        let positions = [-1.4, -0.85, -0.45, 0.25, 0.62, 1.38, -1.85, -0.2, 0.42, 0.78, -1.12, 1.65];
        let radii = [0.095, 0.055, 0.135, 0.04, 0.072, 0.048, 0.16, 0.028, 0.06, 0.036, 0.11, 0.08];
        for k in 0..ghost_count {
            let t = positions[k % positions.len()];
            let g_rad = radii[k % radii.len()] * size;
            let hue_shift = (k as f32) * 0.29;
            ghosts.push(GhostSpec {
                cx: px + dx_axis * t,
                cy: py + dy_axis * t,
                rad: g_rad,
                max_r2: (g_rad * 1.25).powi(2),
                ring_w: if k % 2 == 0 { 0.42 } else { 0.15 },
                tint: [
                    0.7 + 0.5 * hue_shift.cos(),
                    0.7 + 0.5 * (hue_shift + 2.1).cos(),
                    0.75 + 0.5 * (hue_shift + 4.2).cos(),
                ],
            });
        }

        for y in 0..h {
            let ny = y as f32 / min_dim;
            let row_offset = y * w;
            for x in 0..w {
                let nx = x as f32 / min_dim;
                let rx = (nx - hx) * inv_size;
                let ry = (ny - hy) * inv_size;
                let dist = (rx * rx + ry * ry).sqrt();
                let lrx = rx * cos_r + ry * sin_r;
                let lry = -rx * sin_r + ry * cos_r;

                let core = fast_exp_neg(dist * 18.0) * 2.3 + fast_exp_neg(dist * 4.6) * 0.55;
                let shimmer = 0.92 + 0.12 * value_noise_2d(nx * 14.0, ny * 14.0, 42);

                let rays = if dist < 1.35 {
                    let theta = lry.atan2(lrx);
                    let c4 = (theta * 4.0).cos().abs();
                    let c4_4 = c4 * c4 * c4 * c4;
                    let c8 = (theta * 8.0 + 0.4).cos().abs();
                    let c8_8 = c8 * c8 * c8 * c8 * c8 * c8 * c8 * c8;
                    (c4_4 * c4_4 * c4) * fast_exp_neg(dist * 2.8) * 0.68
                        + (c8_8 * c8_8) * fast_exp_neg(dist * 4.2) * 0.35
                } else { 0.0 };

                let streak = fast_exp_neg(lry.abs() * 88.0) * fast_exp_neg(lrx.abs() * 2.2) * anamorphic * 1.15;

                let (rr, rg, rb) = if (dist - 0.36).abs() < 0.22 {
                    (
                        fast_exp_neg((dist - (0.36 - 0.022 * chroma)).powi(2) * 165.0),
                        fast_exp_neg((dist - 0.36).powi(2) * 165.0),
                        fast_exp_neg((dist - (0.36 + 0.022 * chroma)).powi(2) * 165.0),
                    )
                } else { (0.0, 0.0, 0.0) };

                let mut fx = [
                    (core * shimmer + rays) * base_lin[0] + streak * (base_lin[0] * 0.45 + 0.25) + rr * 0.08 * chroma,
                    (core * shimmer + rays) * base_lin[1] + streak * (base_lin[1] * 0.65 + 0.45) + rg * 0.09 * chroma,
                    (core * shimmer + rays) * base_lin[2] + streak * (base_lin[2] * 0.90 + 0.85) + rb * 0.11 * chroma,
                ];

                for g in &ghosts {
                    let gx = nx - g.cx;
                    let gy = ny - g.cy;
                    let gd2 = gx * gx + gy * gy;
                    if gd2 > g.max_r2 { continue; }
                    let u = polygon_iris_factor(gx, gy, 6, 0.15, rot_rad) / g.rad.max(1e-4);
                    if u > 1.1 { continue; }
                    let disc = (1.0 - smoothstep(0.86, 1.02, u)) * 0.12;
                    let rim = fast_exp_neg((u - 0.93).powi(2) * 95.0) * g.ring_w * 0.24;
                    let ge = disc + rim;
                    fx[0] += ge * g.tint[0] * base_lin[0] * (1.0 + 0.15 * chroma);
                    fx[1] += ge * g.tint[1] * base_lin[1];
                    fx[2] += ge * g.tint[2] * base_lin[2] * (1.0 + 0.22 * chroma);
                }

                fx[0] *= master;
                fx[1] *= master;
                fx[2] *= master;
                let idx = row_offset + x;
                pixels[idx] = composite_optical_premul(pixels[idx], fx, blend, affect_alpha, mix);
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 7. VAMPIRE Streaks
// ---------------------------------------------------------------------------

pub struct Streaks;

static STREAKS_PARAMS: &[ParamDef] = &[
    ParamDef::slider("threshold", "Threshold", 0.45, 0.0, 2.0, 0.0, 1.2, 2),
    ParamDef::slider("length", "Streak Length", 85.0, 0.0, 400.0, 0.0, 220.0, 1),
    ParamDef::angle("angle", "Angle", 0.0),
    ParamDef::slider("intensity", "Intensity", 2.0, 0.0, 10.0, 0.0, 5.0, 2),
    ParamDef::color("color", "Streak Tint", [0.48, 0.78, 1.0, 1.0]),
    ParamDef::slider("chroma_spread", "Chromatic Spread", 0.35, 0.0, 2.0, 0.0, 1.5, 2),
    ParamDef::popup("blend_mode", "Blend Mode", BLEND_MODE_OPTIONS, 1),
    ParamDef::slider("affect_alpha", "Affect Alpha", 100.0, 0.0, 100.0, 0.0, 100.0, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static STREAKS_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.light.streaks",
    name: "VAMPIRE Streaks",
    category: CAT_LIGHT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Anamorphic directional highlight streaks with arbitrary angle and subtle chromatic fringe dispersion.",
    abi_version: 1,
    params: STREAKS_PARAMS,
};

impl VampireEffect for Streaks {
    fn manifest(&self) -> &'static EffectManifest { &STREAKS_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let threshold = r.f32_clamped(0.45, 0.0, 3.0);
        let length = ctx.frame.px(r.f32_clamped(85.0, 0.0, 800.0));
        let angle_rad = r.f32(0.0) * PI / 180.0;
        let intensity = r.f32_clamped(2.0, 0.0, 15.0);
        let color = r.color([0.48, 0.78, 1.0, 1.0]);
        let chroma = r.f32_clamped(0.35, 0.0, 2.5);
        let blend = BlendMode::from_index(r.index(1));
        let affect_alpha = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || length <= 0.1 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let tint_lin = srgb_to_linear([color[0], color[1], color[2]]);
        let mut energy = ctx.pool.acquire(w, h);
        extract_threshold_energy(pixels, &mut energy.pixels, threshold, 0.12, 1.15, tint_lin);

        let mut streak = ctx.pool.acquire(w, h);
        directional_blur_pass(FrameSlice::new(w, h, &energy.pixels), &mut streak.pixels, angle_rad, length, 21, EdgeMode::Transparent);

        let s_view = FrameSlice::new(w, h, &streak.pixels);
        let shift = length * 0.06 * chroma;
        let (sa, ca) = angle_rad.sin_cos();

        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let base = streak.pixels[i];
                let fx = if chroma > 0.02 {
                    let sr = s_view.sample_bilinear(x as f32 - ca * shift, y as f32 - sa * shift, EdgeMode::Transparent);
                    let sb = s_view.sample_bilinear(x as f32 + ca * shift, y as f32 + sa * shift, EdgeMode::Transparent);
                    [sr[0] * intensity * 1.6, base[1] * intensity * 1.6, sb[2] * intensity * 1.6]
                } else {
                    [base[0] * intensity * 1.6, base[1] * intensity * 1.6, base[2] * intensity * 1.6]
                };
                pixels[i] = composite_optical_premul(pixels[i], fx, blend, affect_alpha, mix);
            }
        }
        ctx.pool.release(energy);
        ctx.pool.release(streak);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 8. VAMPIRE Glare
// ---------------------------------------------------------------------------

pub struct Glare;

static GLARE_PARAMS: &[ParamDef] = &[
    ParamDef::slider("threshold", "Threshold", 0.55, 0.0, 2.0, 0.0, 1.2, 2),
    ParamDef::slider("intensity", "Intensity", 1.7, 0.0, 8.0, 0.0, 4.0, 2),
    ParamDef::slider("size", "Glare Size", 42.0, 2.0, 200.0, 4.0, 120.0, 1),
    ParamDef::slider("points", "Spike Points", 6.0, 2.0, 12.0, 2.0, 10.0, 0),
    ParamDef::angle("rotation", "Rotation", 15.0),
    ParamDef::slider("rainbow", "Diffraction Rainbow", 0.7, 0.0, 2.0, 0.0, 1.5, 2),
    ParamDef::color("color", "Tint", [1.0, 0.96, 0.92, 1.0]),
    ParamDef::popup("blend_mode", "Blend Mode", BLEND_MODE_OPTIONS, 1),
    ParamDef::slider("affect_alpha", "Affect Alpha", 100.0, 0.0, 100.0, 0.0, 100.0, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static GLARE_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.light.glare",
    name: "VAMPIRE Glare",
    category: CAT_LIGHT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Diffraction rainbow halos and multi-point specular spikes generated around overbright highlights.",
    abi_version: 1,
    params: GLARE_PARAMS,
};

impl VampireEffect for Glare {
    fn manifest(&self) -> &'static EffectManifest { &GLARE_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let threshold = r.f32_clamped(0.55, 0.0, 3.0);
        let intensity = r.f32_clamped(1.7, 0.0, 12.0);
        let size = ctx.frame.px(r.f32_clamped(42.0, 1.0, 300.0));
        let points = (r.f32_clamped(6.0, 2.0, 12.0).round() as usize).max(2);
        let rot = r.f32(15.0) * PI / 180.0;
        let rainbow = r.f32_clamped(0.7, 0.0, 3.0);
        let color = r.color([1.0, 0.96, 0.92, 1.0]);
        let blend = BlendMode::from_index(r.index(1));
        let affect_alpha = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let len = w * h;
        let tint_lin = srgb_to_linear([color[0], color[1], color[2]]);
        let mut energy = ctx.pool.acquire(w, h);
        extract_threshold_energy(pixels, &mut energy.pixels, threshold, 0.1, 1.0, tint_lin);

        // Multi-angle diffraction spikes combined into glare buffer + radial chromatic halo
        let mut accum = ctx.pool.acquire(w, h);
        let mut tmp = ctx.pool.acquire(w, h);
        let rays = points / 2;
        let e_view = FrameSlice::new(w, h, &energy.pixels);
        for k in 0..rays {
            let ang = rot + (k as f32) * (PI / rays.max(1) as f32);
            directional_blur_pass(e_view, &mut tmp.pixels, ang, size, 13, EdgeMode::Transparent);
            let w_k = 1.0 / rays.max(1) as f32;
            for i in 0..len {
                accum.pixels[i][0] += tmp.pixels[i][0] * w_k;
                accum.pixels[i][1] += tmp.pixels[i][1] * w_k;
                accum.pixels[i][2] += tmp.pixels[i][2] * w_k;
            }
        }
        // Chromatic pyramid halo layered with spike diffraction
        multi_scale_glow_pyramid(
            e_view, size * 0.75, [1.0, 1.0], 1.25,
            [1.0 - 0.2 * rainbow, 1.0, 1.0 + 0.35 * rainbow],
            &mut tmp.pixels, ctx.pool,
        );
        for i in 0..len {
            let fx = [
                (accum.pixels[i][0] * 1.45 + tmp.pixels[i][0] * (0.45 + 0.35 * rainbow)) * intensity,
                (accum.pixels[i][1] * 1.45 + tmp.pixels[i][1] * (0.45 + 0.20 * rainbow)) * intensity,
                (accum.pixels[i][2] * 1.45 + tmp.pixels[i][2] * (0.45 + 0.45 * rainbow)) * intensity,
            ];
            pixels[i] = composite_optical_premul(pixels[i], fx, blend, affect_alpha, mix);
        }
        ctx.pool.release(energy);
        ctx.pool.release(accum);
        ctx.pool.release(tmp);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 9. VAMPIRE Starburst
// ---------------------------------------------------------------------------

pub struct Starburst;

static STARBURST_PARAMS: &[ParamDef] = &[
    ParamDef::slider("threshold", "Threshold", 0.58, 0.0, 2.0, 0.0, 1.2, 2),
    ParamDef::slider("intensity", "Intensity", 2.2, 0.0, 10.0, 0.0, 5.0, 2),
    ParamDef::slider("ray_count", "Ray Points", 8.0, 4.0, 16.0, 4.0, 12.0, 0),
    ParamDef::slider("spike_length", "Spike Length", 68.0, 4.0, 260.0, 8.0, 160.0, 1),
    ParamDef::angle("rotation", "Rotation", 22.5),
    ParamDef::slider("hue_fringe", "Spectral Fringe", 0.45, 0.0, 2.0, 0.0, 1.5, 2),
    ParamDef::color("color", "Star Color", [1.0, 0.94, 0.86, 1.0]),
    ParamDef::popup("blend_mode", "Blend Mode", BLEND_MODE_OPTIONS, 1),
    ParamDef::slider("affect_alpha", "Affect Alpha", 100.0, 0.0, 100.0, 0.0, 100.0, 0),
    ParamDef::slider("mix", "Mix", 100.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static STARBURST_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.light.starburst",
    name: "VAMPIRE Starburst",
    category: CAT_LIGHT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Razor-sharp multi-point specular diffraction spikes around bright highlights.",
    abi_version: 1,
    params: STARBURST_PARAMS,
};

impl VampireEffect for Starburst {
    fn manifest(&self) -> &'static EffectManifest { &STARBURST_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let threshold = r.f32_clamped(0.58, 0.0, 3.0);
        let intensity = r.f32_clamped(2.2, 0.0, 15.0);
        let rays = ((r.f32_clamped(8.0, 4.0, 16.0).round() as usize) / 2).max(2);
        let spike_len = ctx.frame.px(r.f32_clamped(68.0, 2.0, 400.0));
        let rot = r.f32(22.5) * PI / 180.0;
        let fringe = r.f32_clamped(0.45, 0.0, 2.5);
        let color = r.color([1.0, 0.94, 0.86, 1.0]);
        let blend = BlendMode::from_index(r.index(1));
        let affect_alpha = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        let mix = r.f32_clamped(100.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let len = w * h;
        let tint_lin = srgb_to_linear([color[0], color[1], color[2]]);
        let mut energy = ctx.pool.acquire(w, h);
        extract_threshold_energy(pixels, &mut energy.pixels, threshold, 0.06, 1.15, tint_lin);
        let e_view = FrameSlice::new(w, h, &energy.pixels);

        let mut accum = ctx.pool.acquire(w, h);
        let mut tmp = ctx.pool.acquire(w, h);
        let inv_r = 1.0 / rays as f32;
        for k in 0..rays {
            let ang = rot + (k as f32) * (PI * inv_r);
            directional_blur_pass(e_view, &mut tmp.pixels, ang, spike_len, 17, EdgeMode::Transparent);
            let phase = (k as f32) * inv_r * TAU;
            let rf = 1.0 + 0.35 * fringe * phase.cos();
            let gf = 1.0 + 0.35 * fringe * (phase + 2.1).cos();
            let bf = 1.0 + 0.35 * fringe * (phase + 4.2).cos();
            for i in 0..len {
                accum.pixels[i][0] += tmp.pixels[i][0] * inv_r * rf;
                accum.pixels[i][1] += tmp.pixels[i][1] * inv_r * gf;
                accum.pixels[i][2] += tmp.pixels[i][2] * inv_r * bf;
            }
        }
        for i in 0..len {
            let fx = [accum.pixels[i][0] * intensity * 1.8, accum.pixels[i][1] * intensity * 1.8, accum.pixels[i][2] * intensity * 1.8];
            pixels[i] = composite_optical_premul(pixels[i], fx, blend, affect_alpha, mix);
        }
        ctx.pool.release(energy);
        ctx.pool.release(accum);
        ctx.pool.release(tmp);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 10. VAMPIRE Soft Light
// ---------------------------------------------------------------------------

pub struct SoftLight;

static SOFT_LIGHT_PARAMS: &[ParamDef] = &[
    ParamDef::slider("radius", "Diffusion Radius", 22.0, 0.0, 200.0, 0.0, 100.0, 1),
    ParamDef::slider("threshold", "Highlight Bias", 0.20, 0.0, 1.5, 0.0, 1.0, 2),
    ParamDef::slider("warmth", "Warm Halation", 0.22, -1.0, 1.0, -1.0, 1.0, 2),
    ParamDef::slider("contrast_keep", "Contrast Preserve", 55.0, 0.0, 100.0, 0.0, 100.0, 0),
    ParamDef::slider("mix", "Mix", 45.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static SOFT_LIGHT_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.light.soft_light",
    name: "VAMPIRE Soft Light",
    category: CAT_LIGHT,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Silky mist-filter soft focus and subtle filmic halation wrap preserving dark contrast.",
    abi_version: 1,
    params: SOFT_LIGHT_PARAMS,
};

impl VampireEffect for SoftLight {
    fn manifest(&self) -> &'static EffectManifest { &SOFT_LIGHT_MANIFEST }

    fn render(&self, ctx: &mut EffectRenderCtx<'_>, params: &[f64], pixels: &mut [[f32; 4]]) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let radius = ctx.frame.px(r.f32_clamped(22.0, 0.0, 400.0));
        let threshold = r.f32_clamped(0.20, 0.0, 2.0);
        let warmth = r.f32_clamped(0.22, -1.0, 1.0);
        let contrast_keep = r.f32_clamped(55.0, 0.0, 100.0) / 100.0;
        let mix = r.f32_clamped(45.0, 0.0, 100.0) / 100.0;
        if !r.bool(true) || mix <= 1e-4 || radius <= 0.1 { return Ok(()); }

        let (w, h) = (ctx.frame.width, ctx.frame.height);
        let len = w * h;
        let mut soft_src = ctx.pool.acquire(w, h);
        extract_threshold_energy(
            pixels, &mut soft_src.pixels, threshold, 0.35, 1.0,
            [(1.0 + 0.28 * warmth).max(0.4), 1.0, (1.0 - 0.28 * warmth).max(0.4)],
        );
        let mut blurred = ctx.pool.acquire(w, h);
        fast_gaussian_blur(FrameSlice::new(w, h, &soft_src.pixels), &mut blurred.pixels, radius, radius, 2, EdgeMode::Clamp, ctx.pool);

        for i in 0..len {
            let (rgb, a) = unpremul(pixels[i]);
            if a <= 1e-6 { continue; }
            let lin = srgb_to_linear(rgb);
            let b = blurred.pixels[i];
            let sl = [
                lin[0] + b[0] * (1.0 - lin[0].clamp(0.0, 0.9) * contrast_keep),
                lin[1] + b[1] * (1.0 - lin[1].clamp(0.0, 0.9) * contrast_keep),
                lin[2] + b[2] * (1.0 - lin[2].clamp(0.0, 0.9) * contrast_keep),
            ];
            let out = [lin[0] + (sl[0] - lin[0]) * mix, lin[1] + (sl[1] - lin[1]) * mix, lin[2] + (sl[2] - lin[2]) * mix];
            pixels[i] = premul(linear_to_srgb(out), a);
        }
        ctx.pool.release(soft_src);
        ctx.pool.release(blurred);
        Ok(())
    }
}
