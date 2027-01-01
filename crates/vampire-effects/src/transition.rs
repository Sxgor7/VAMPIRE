//! Category F: Transition effects.

use crate::{EffectRenderCtx, VampireEffect};
use vampire_anim::{midpoint_peak_envelope, shape_transition_progress};
use vampire_core::color::{
    clamp01, composite_optical_premul, linear_to_srgb, luma, premul, srgb_to_linear, unpremul,
};
use vampire_core::filter::{directional_blur_pass, fast_gaussian_blur, multi_scale_glow_pyramid};
use vampire_core::noise::{hash_u32, value_noise_2d};
use vampire_core::{BlendMode, EdgeMode, FrameSlice};
use vampire_params::{EffectManifest, FlatReader, ParamDef};

const CAT_TRANSITION: &str = "VAMPIRE Transitions";
const TRANS_MODES: &[&str] = &[
    "Pulse Over Layer",
    "Fade Out (To Alpha)",
    "Fade In (From Alpha)",
    "Cross-Clip (Incoming / Next Frame)",
];
const DISSOLVE_STYLES: &[&str] = &[
    "Optical Linear",
    "Film Additive Dip",
    "Luma Key Wipe",
    "Turbulent Burn",
];

pub fn register(out: &mut Vec<Box<dyn VampireEffect>>) {
    out.push(Box::new(FlashTransition));
    out.push(Box::new(LightSweepTransition));
    out.push(Box::new(ZoomTransition));
    out.push(Box::new(GlitchTransition));
    out.push(Box::new(RadialWipeTransition));
    out.push(Box::new(DissolveTransition));
    out.push(Box::new(BlurTransition));
    out.push(Box::new(DistortionTransition));
}

#[inline]
fn blend_base_transition(
    mode: i32,
    t: f32,
    pixels: &mut [[f32; 4]],
    other: Option<FrameSlice<'_>>,
) {
    let len = pixels.len();
    for i in 0..len {
        let a = pixels[i];
        match mode {
            1 => {
                let k = 1.0 - t;
                pixels[i] = [a[0] * k, a[1] * k, a[2] * k, a[3] * k];
            }
            2 => {
                pixels[i] = [a[0] * t, a[1] * t, a[2] * t, a[3] * t];
            }
            3 => {
                if let Some(b_view) = other {
                    let b = b_view.pixels[i];
                    pixels[i] = [
                        a[0] + (b[0] - a[0]) * t,
                        a[1] + (b[1] - a[1]) * t,
                        a[2] + (b[2] - a[2]) * t,
                        a[3] + (b[3] - a[3]) * t,
                    ];
                }
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// 1. VAMPIRE Flash Transition (ABI 2)
// ---------------------------------------------------------------------------

pub struct FlashTransition;

static FLASH_TRANS_PARAMS: &[ParamDef] = &[
    ParamDef::slider("progress", "Progress (%)", 50.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("speed", "Flash Speed", 1.5, 0.4, 5.0, 0.5, 4.0, 2),
    ParamDef::slider("peak_brightness", "Peak Brightness", 3.0, 0.0, 10.0, 0.0, 6.0, 2),
    ParamDef::slider("glow_radius", "Glow Radius", 48.0, 0.0, 250.0, 0.0, 150.0, 1),
    ParamDef::color("flash_color", "Flash Color", [1.0, 0.94, 0.86, 1.0]),
    ParamDef::slider("slow_in", "Slow In", 0.25, 0.0, 0.95, 0.0, 0.9, 2),
    ParamDef::slider("slow_out", "Slow Out", 0.25, 0.0, 0.95, 0.0, 0.9, 2),
    ParamDef::popup("mode", "Transition Mode", TRANS_MODES, 0),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static FLASH_TRANS_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.transition.flash",
    name: "VAMPIRE Flash Transition",
    category: CAT_TRANSITION,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Exposure and highlight bloom flash transition with Slow In/Out curve shaping and optional incoming clip crossfade.",
    abi_version: 2,
    params: FLASH_TRANS_PARAMS,
};

impl VampireEffect for FlashTransition {
    fn manifest(&self) -> &'static EffectManifest {
        &FLASH_TRANS_MANIFEST
    }

    fn render(
        &self,
        ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let raw_prog = r.f32_clamped(50.0, 0.0, 100.0) / 100.0;
        let speed = r.f32_clamped(1.5, 0.25, 6.0);
        let peak_bright = r.f32_clamped(3.0, 0.0, 16.0);
        let glow_radius = ctx.frame.px(r.f32_clamped(48.0, 0.0, 400.0));
        let flash_col = r.color([1.0, 0.94, 0.86, 1.0]);
        let slow_in = r.f32_clamped(0.25, 0.0, 0.95);
        let slow_out = r.f32_clamped(0.25, 0.0, 0.95);
        let mode = r.index(0);
        let enabled = r.bool(true);

        if !enabled {
            return Ok(());
        }

        let t = shape_transition_progress(raw_prog, slow_in, slow_out);
        let env = midpoint_peak_envelope(t, 1.35 / speed.max(0.25));

        let w = ctx.frame.width;
        let h = ctx.frame.height;
        let len = w * h;

        blend_base_transition(mode, t, pixels, ctx.secondary.or(ctx.next));

        if env <= 1e-4 || peak_bright <= 1e-4 {
            return Ok(());
        }

        let flash_lin = srgb_to_linear([flash_col[0], flash_col[1], flash_col[2]]);
        let exp_mul = 1.0 + env * peak_bright;

        let mut energy = ctx.pool.acquire(w, h);
        for i in 0..len {
            let (rgb, a) = unpremul(pixels[i]);
            let lin = srgb_to_linear(rgb);
            let boosted = [
                (lin[0] * exp_mul + flash_lin[0] * env * peak_bright * 0.35) * a,
                (lin[1] * exp_mul + flash_lin[1] * env * peak_bright * 0.35) * a,
                (lin[2] * exp_mul + flash_lin[2] * env * peak_bright * 0.35) * a,
            ];
            energy.pixels[i] = [boosted[0], boosted[1], boosted[2], a];
            let srgb = linear_to_srgb([
                lin[0] * (1.0 + env * peak_bright * 0.75),
                lin[1] * (1.0 + env * peak_bright * 0.75),
                lin[2] * (1.0 + env * peak_bright * 0.75),
            ]);
            pixels[i] = premul(srgb, a);
        }

        let mut glow = ctx.pool.acquire(w, h);
        multi_scale_glow_pyramid(
            FrameSlice::new(w, h, &energy.pixels),
            glow_radius * (0.35 + 0.65 * env),
            [1.15, 0.9],
            1.25,
            [1.0, 1.05, 1.1],
            &mut glow.pixels,
            ctx.pool,
        );

        for i in 0..len {
            let fx = [
                glow.pixels[i][0] * env * 1.1,
                glow.pixels[i][1] * env * 1.1,
                glow.pixels[i][2] * env * 1.1,
            ];
            pixels[i] = composite_optical_premul(pixels[i], fx, BlendMode::Screen, 1.0, 1.0);
        }

        ctx.pool.release(energy);
        ctx.pool.release(glow);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 2. VAMPIRE Light Sweep Transition (ABI 2)
// ---------------------------------------------------------------------------

pub struct LightSweepTransition;

static LIGHT_SWEEP_PARAMS: &[ParamDef] = &[
    ParamDef::slider("progress", "Progress (%)", 50.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::angle("angle", "Sweep Angle", -22.0),
    ParamDef::slider("beam_width", "Beam Width", 0.24, 0.04, 1.0, 0.05, 0.6, 2),
    ParamDef::slider("intensity", "Beam Intensity", 2.4, 0.0, 8.0, 0.0, 5.0, 2),
    ParamDef::color("beam_color", "Beam Color", [1.0, 0.92, 0.76, 1.0]),
    ParamDef::slider("softness", "Wipe Edge Softness", 0.14, 0.01, 0.6, 0.02, 0.4, 2),
    ParamDef::slider("slow_in", "Slow In", 0.2, 0.0, 0.95, 0.0, 0.9, 2),
    ParamDef::slider("slow_out", "Slow Out", 0.2, 0.0, 0.95, 0.0, 0.9, 2),
    ParamDef::popup("mode", "Transition Mode", TRANS_MODES, 3),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static LIGHT_SWEEP_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.transition.light_sweep",
    name: "VAMPIRE Light Sweep",
    category: CAT_TRANSITION,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Sweeping optical light beam transition that cuts across the frame with a bright volumetric edge.",
    abi_version: 2,
    params: LIGHT_SWEEP_PARAMS,
};

impl VampireEffect for LightSweepTransition {
    fn manifest(&self) -> &'static EffectManifest {
        &LIGHT_SWEEP_MANIFEST
    }

    fn render(
        &self,
        ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let raw_prog = r.f32_clamped(50.0, 0.0, 100.0) / 100.0;
        let angle = r.angle(-22.0);
        let beam_width = r.f32_clamped(0.24, 0.02, 1.2);
        let intensity = r.f32_clamped(2.4, 0.0, 12.0);
        let beam_col = r.color([1.0, 0.92, 0.76, 1.0]);
        let softness = r.f32_clamped(0.14, 0.005, 0.8);
        let slow_in = r.f32_clamped(0.2, 0.0, 0.95);
        let slow_out = r.f32_clamped(0.2, 0.0, 0.95);
        let mode = r.index(3);
        let enabled = r.bool(true);

        if !enabled {
            return Ok(());
        }

        let t = shape_transition_progress(raw_prog, slow_in, slow_out);
        let env = midpoint_peak_envelope(t, 1.15);
        let (sin_a, cos_a) = angle.sin_cos();

        let w = ctx.frame.width;
        let h = ctx.frame.height;
        let wf = w.max(1) as f32;
        let hf = h.max(1) as f32;
        let beam_pos = -0.85 + t * 1.70;
        let beam_lin = srgb_to_linear([beam_col[0], beam_col[1], beam_col[2]]);
        let other = ctx.secondary.or(ctx.next);

        for y in 0..h {
            let ny = y as f32 / hf - 0.5;
            for x in 0..w {
                let nx = x as f32 / wf - 0.5;
                let proj = nx * cos_a + ny * sin_a;
                let reveal = ((beam_pos - proj) / softness + 0.5).clamp(0.0, 1.0);
                let reveal_sm = reveal * reveal * (3.0 - 2.0 * reveal);

                let idx = y * w + x;
                let a = pixels[idx];
                let mut base = match mode {
                    1 => {
                        let k = 1.0 - reveal_sm;
                        [a[0] * k, a[1] * k, a[2] * k, a[3] * k]
                    }
                    2 => [a[0] * reveal_sm, a[1] * reveal_sm, a[2] * reveal_sm, a[3] * reveal_sm],
                    3 => {
                        if let Some(bv) = other {
                            let b = bv.pixels[idx];
                            [
                                a[0] + (b[0] - a[0]) * reveal_sm,
                                a[1] + (b[1] - a[1]) * reveal_sm,
                                a[2] + (b[2] - a[2]) * reveal_sm,
                                a[3] + (b[3] - a[3]) * reveal_sm,
                            ]
                        } else {
                            a
                        }
                    }
                    _ => a,
                };

                let dist = (proj - beam_pos).abs() / beam_width;
                let beam = (-dist * dist * 3.5).exp() * (0.35 + 0.65 * env) * intensity;
                if beam > 1e-4 {
                    let fx_srgb = linear_to_srgb([
                        beam_lin[0] * beam,
                        beam_lin[1] * beam,
                        beam_lin[2] * beam,
                    ]);
                    let alpha = base[3].max(0.05);
                    base = composite_optical_premul(
                        [base[0], base[1], base[2], base[3].max(alpha * (beam * 0.2).min(1.0))],
                        fx_srgb,
                        BlendMode::Screen,
                        1.0,
                        1.0,
                    );
                }
                pixels[idx] = base;
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 3. VAMPIRE Zoom Transition (ABI 2)
// ---------------------------------------------------------------------------

pub struct ZoomTransition;

static ZOOM_TRANS_PARAMS: &[ParamDef] = &[
    ParamDef::slider("progress", "Progress (%)", 50.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("zoom_amount", "Zoom Surge", 1.85, -0.8, 5.0, -0.5, 4.0, 2),
    ParamDef::slider("radial_blur", "Radial Streak Blur", 0.45, 0.0, 1.5, 0.0, 1.0, 2),
    ParamDef::slider("chroma", "Chromatic Dispersion", 0.25, 0.0, 1.5, 0.0, 1.0, 2),
    ParamDef::point("center", "Zoom Focal Center", [0.5, 0.5]),
    ParamDef::slider("slow_in", "Slow In", 0.2, 0.0, 0.95, 0.0, 0.9, 2),
    ParamDef::slider("slow_out", "Slow Out", 0.2, 0.0, 0.95, 0.0, 0.9, 2),
    ParamDef::popup("mode", "Transition Mode", TRANS_MODES, 3),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static ZOOM_TRANS_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.transition.zoom",
    name: "VAMPIRE Zoom Transition",
    category: CAT_TRANSITION,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Optical speed-ramp zoom crash transition with radial streak blur and edge chromatic dispersion.",
    abi_version: 2,
    params: ZOOM_TRANS_PARAMS,
};

impl VampireEffect for ZoomTransition {
    fn manifest(&self) -> &'static EffectManifest {
        &ZOOM_TRANS_MANIFEST
    }

    fn render(
        &self,
        ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let raw_prog = r.f32_clamped(50.0, 0.0, 100.0) / 100.0;
        let zoom_amt = r.f32_clamped(1.85, -0.85, 6.0);
        let radial_blur = r.f32_clamped(0.45, 0.0, 2.0);
        let chroma = r.f32_clamped(0.25, 0.0, 2.0);
        let center = r.point([ctx.frame.width as f32 * 0.5, ctx.frame.height as f32 * 0.5]);
        let slow_in = r.f32_clamped(0.2, 0.0, 0.95);
        let slow_out = r.f32_clamped(0.2, 0.0, 0.95);
        let mode = r.index(3);
        let enabled = r.bool(true);

        if !enabled {
            return Ok(());
        }

        let t = shape_transition_progress(raw_prog, slow_in, slow_out);
        let env = midpoint_peak_envelope(t, 1.0);
        let w = ctx.frame.width;
        let h = ctx.frame.height;
        let other = ctx.secondary.or(ctx.next);
        let src_a = ctx.pool.acquire_copy(w, h, pixels);
        let view_a = FrameSlice::new(w, h, &src_a.pixels);

        let scale_a = 1.0 / (1.0 + t * zoom_amt).max(0.12);
        let scale_b = 1.0 / (1.0 - (1.0 - t) * zoom_amt * 0.55).clamp(0.18, 3.0);
        let blur_span = env * radial_blur * 0.28;
        let c_shift = env * chroma * 0.035;
        let samples = 7usize;

        for y in 0..h {
            let dy = y as f32 - center[1];
            for x in 0..w {
                let dx = x as f32 - center[0];

                let sample_zoom = |view: FrameSlice<'_>, base_scale: f32| -> [f32; 4] {
                    let mut acc = [0.0f32; 4];
                    for s in 0..samples {
                        let frac = s as f32 / (samples - 1) as f32 - 0.5;
                        let st = base_scale * (1.0 + frac * blur_span);
                        if c_shift > 1e-4 {
                            let sr = view.sample_bilinear(center[0] + dx * st * (1.0 + c_shift), center[1] + dy * st * (1.0 + c_shift), EdgeMode::Mirror);
                            let sg = view.sample_bilinear(center[0] + dx * st, center[1] + dy * st, EdgeMode::Mirror);
                            let sb = view.sample_bilinear(center[0] + dx * st * (1.0 - c_shift), center[1] + dy * st * (1.0 - c_shift), EdgeMode::Mirror);
                            acc[0] += sr[0];
                            acc[1] += sg[1];
                            acc[2] += sb[2];
                            acc[3] += sg[3];
                        } else {
                            let sp = view.sample_bilinear(center[0] + dx * st, center[1] + dy * st, EdgeMode::Mirror);
                            acc[0] += sp[0];
                            acc[1] += sp[1];
                            acc[2] += sp[2];
                            acc[3] += sp[3];
                        }
                    }
                    let inv = 1.0 / samples as f32;
                    [acc[0] * inv, acc[1] * inv, acc[2] * inv, acc[3] * inv]
                };

                let pa = sample_zoom(view_a, scale_a);
                let idx = y * w + x;
                pixels[idx] = match mode {
                    1 => {
                        let k = 1.0 - t;
                        [pa[0] * k, pa[1] * k, pa[2] * k, pa[3] * k]
                    }
                    2 => [pa[0] * t, pa[1] * t, pa[2] * t, pa[3] * t],
                    3 => {
                        if let Some(vb) = other {
                            let pb = sample_zoom(vb, scale_b);
                            [
                                pa[0] + (pb[0] - pa[0]) * t,
                                pa[1] + (pb[1] - pa[1]) * t,
                                pa[2] + (pb[2] - pa[2]) * t,
                                pa[3] + (pb[3] - pa[3]) * t,
                            ]
                        } else {
                            pa
                        }
                    }
                    _ => {
                        let pulse = view_a.pixels[idx];
                        [
                            pulse[0] + (pa[0] - pulse[0]) * env,
                            pulse[1] + (pa[1] - pulse[1]) * env,
                            pulse[2] + (pa[2] - pulse[2]) * env,
                            pulse[3] + (pa[3] - pulse[3]) * env,
                        ]
                    }
                };
            }
        }

        ctx.pool.release(src_a);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 4. VAMPIRE Glitch Transition (ABI 2)
// ---------------------------------------------------------------------------

pub struct GlitchTransition;

static GLITCH_TRANS_PARAMS: &[ParamDef] = &[
    ParamDef::slider("progress", "Progress (%)", 50.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("intensity", "Glitch Burst (%)", 75.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("slice_scale", "Slice / Block Size", 24.0, 4.0, 120.0, 8.0, 64.0, 1),
    ParamDef::slider("rgb_split", "RGB Split (px)", 18.0, 0.0, 120.0, 0.0, 60.0, 1),
    ParamDef::slider("slow_in", "Slow In", 0.2, 0.0, 0.95, 0.0, 0.9, 2),
    ParamDef::slider("slow_out", "Slow Out", 0.2, 0.0, 0.95, 0.0, 0.9, 2),
    ParamDef::slider("seed", "Seed", 808.0, 0.0, 10000.0, 0.0, 2000.0, 0),
    ParamDef::popup("mode", "Transition Mode", TRANS_MODES, 3),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static GLITCH_TRANS_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.transition.glitch",
    name: "VAMPIRE Glitch Transition",
    category: CAT_TRANSITION,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Midpoint-peaking digital corruption cut with stochastic block swaps between A and B clips, slice tears, and RGB shift.",
    abi_version: 2,
    params: GLITCH_TRANS_PARAMS,
};

impl VampireEffect for GlitchTransition {
    fn manifest(&self) -> &'static EffectManifest {
        &GLITCH_TRANS_MANIFEST
    }

    fn render(
        &self,
        ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let raw_prog = r.f32_clamped(50.0, 0.0, 100.0) / 100.0;
        let intensity = r.f32_clamped(75.0, 0.0, 100.0) / 100.0;
        let slice_sz = ctx.frame.px(r.f32_clamped(24.0, 4.0, 200.0)).max(2.0);
        let rgb_split = ctx.frame.px(r.f32_clamped(18.0, 0.0, 200.0));
        let slow_in = r.f32_clamped(0.2, 0.0, 0.95);
        let slow_out = r.f32_clamped(0.2, 0.0, 0.95);
        let seed = r.f32_clamped(808.0, 0.0, 100000.0) as u32;
        let mode = r.index(3);
        let enabled = r.bool(true);

        if !enabled {
            return Ok(());
        }

        let t = shape_transition_progress(raw_prog, slow_in, slow_out);
        let env = midpoint_peak_envelope(t, 1.15);
        let burst = env * intensity;

        let w = ctx.frame.width;
        let h = ctx.frame.height;
        let other = ctx.secondary.or(ctx.next);
        let src_a = ctx.pool.acquire_copy(w, h, pixels);
        let view_a = FrameSlice::new(w, h, &src_a.pixels);
        let tick = ((raw_prog * 18.0).floor() as u32).wrapping_add(seed);

        let tear_max = burst * w as f32 * 0.12;
        let split_px = burst * rgb_split;

        for y in 0..h {
            let row_band = (y as f32 / (slice_sz * 0.65)).floor() as u32;
            let row_hash = hash_u32(row_band.wrapping_mul(73856093) ^ tick.wrapping_mul(19349663));
            let row_n = (row_hash & 0xFFFF) as f32 / 65535.0;
            let row_tear = if row_n > (1.0 - burst * 0.55) {
                (((row_hash >> 16) & 0xFF) as f32 / 127.5 - 1.0) * tear_max
            } else {
                0.0
            };

            for x in 0..w {
                let bx = (x as f32 / slice_sz).floor() as u32;
                let by = (y as f32 / slice_sz).floor() as u32;
                let blk_hash = hash_u32(bx.wrapping_mul(2654435761) ^ by.wrapping_mul(2246822519) ^ tick);
                let blk_rand = (blk_hash & 0xFFFF) as f32 / 65535.0;

                // Stochastic block-by-block cut between A and B around t
                let block_cut = if blk_rand < (t + (blk_rand - 0.5) * burst * 0.65).clamp(0.0, 1.0) {
                    1.0
                } else {
                    0.0
                };
                let cut = t + (block_cut - t) * burst;

                let sx = x as f32 + row_tear;
                let sy = y as f32;
                let sample_rgb_split = |view: FrameSlice<'_>| -> [f32; 4] {
                    if split_px > 0.2 {
                        let pr = view.sample_bilinear(sx + split_px, sy, EdgeMode::Repeat);
                        let pg = view.sample_bilinear(sx, sy, EdgeMode::Repeat);
                        let pb = view.sample_bilinear(sx - split_px, sy, EdgeMode::Repeat);
                        [pr[0], pg[1], pb[2], pg[3]]
                    } else {
                        view.sample_bilinear(sx, sy, EdgeMode::Repeat)
                    }
                };

                let pa = sample_rgb_split(view_a);
                let idx = y * w + x;
                pixels[idx] = match mode {
                    1 => {
                        let k = 1.0 - cut;
                        [pa[0] * k, pa[1] * k, pa[2] * k, pa[3] * k]
                    }
                    2 => [pa[0] * cut, pa[1] * cut, pa[2] * cut, pa[3] * cut],
                    3 => {
                        if let Some(vb) = other {
                            let pb = sample_rgb_split(vb);
                            [
                                pa[0] + (pb[0] - pa[0]) * cut,
                                pa[1] + (pb[1] - pa[1]) * cut,
                                pa[2] + (pb[2] - pa[2]) * cut,
                                pa[3] + (pb[3] - pa[3]) * cut,
                            ]
                        } else {
                            pa
                        }
                    }
                    _ => pa,
                };
            }
        }

        ctx.pool.release(src_a);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 5. VAMPIRE Radial Wipe Transition (ABI 2)
// ---------------------------------------------------------------------------

pub struct RadialWipeTransition;

static RADIAL_WIPE_PARAMS: &[ParamDef] = &[
    ParamDef::slider("progress", "Progress (%)", 50.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::angle("start_angle", "Start Angle", -90.0),
    ParamDef::slider("feather", "Edge Feather", 0.05, 0.002, 0.4, 0.005, 0.25, 3),
    ParamDef::slider("blades", "Wipe Blades", 1.0, 1.0, 8.0, 1.0, 6.0, 0),
    ParamDef::checkbox("clockwise", "Clockwise", true),
    ParamDef::point("center", "Wipe Center", [0.5, 0.5]),
    ParamDef::slider("edge_glow", "Edge Highlight", 0.45, 0.0, 3.0, 0.0, 2.0, 2),
    ParamDef::color("edge_color", "Edge Glow Color", [0.92, 0.28, 0.48, 1.0]),
    ParamDef::slider("slow_in", "Slow In", 0.15, 0.0, 0.95, 0.0, 0.9, 2),
    ParamDef::slider("slow_out", "Slow Out", 0.15, 0.0, 0.95, 0.0, 0.9, 2),
    ParamDef::popup("mode", "Transition Mode", TRANS_MODES, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static RADIAL_WIPE_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.transition.radial_wipe",
    name: "VAMPIRE Radial Wipe",
    category: CAT_TRANSITION,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Clock / multi-blade radial wipe with smooth edge feathering and optional luminous wipe edge.",
    abi_version: 2,
    params: RADIAL_WIPE_PARAMS,
};

impl VampireEffect for RadialWipeTransition {
    fn manifest(&self) -> &'static EffectManifest {
        &RADIAL_WIPE_MANIFEST
    }

    fn render(
        &self,
        ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let raw_prog = r.f32_clamped(50.0, 0.0, 100.0) / 100.0;
        let start_ang = r.angle(-90.0);
        let feather = r.f32_clamped(0.05, 0.002, 0.5);
        let blades = r.f32_clamped(1.0, 1.0, 16.0).round();
        let cw = r.bool(true);
        let center = r.point([ctx.frame.width as f32 * 0.5, ctx.frame.height as f32 * 0.5]);
        let edge_glow = r.f32_clamped(0.45, 0.0, 5.0);
        let edge_col = r.color([0.92, 0.28, 0.48, 1.0]);
        let slow_in = r.f32_clamped(0.15, 0.0, 0.95);
        let slow_out = r.f32_clamped(0.15, 0.0, 0.95);
        let mode = r.index(1);
        let enabled = r.bool(true);

        if !enabled {
            return Ok(());
        }

        let t = shape_transition_progress(raw_prog, slow_in, slow_out);
        let env = midpoint_peak_envelope(t, 1.1);
        let w = ctx.frame.width;
        let h = ctx.frame.height;
        let tau = std::f32::consts::TAU;
        let other = ctx.secondary.or(ctx.next);
        let glow_lin = srgb_to_linear([edge_col[0], edge_col[1], edge_col[2]]);

        for y in 0..h {
            let dy = y as f32 - center[1];
            for x in 0..w {
                let dx = x as f32 - center[0];
                let mut theta = dy.atan2(dx) - start_ang;
                if !cw {
                    theta = -theta;
                }
                let sector = (theta.rem_euclid(tau) / tau * blades).fract();
                let reveal = if t <= 1e-4 {
                    0.0
                } else if t >= 0.9999 {
                    1.0
                } else {
                    let edge = ((t - sector) / feather + 0.5).clamp(0.0, 1.0);
                    edge * edge * (3.0 - 2.0 * edge)
                };

                let idx = y * w + x;
                let a = pixels[idx];
                let mut out = match mode {
                    1 => {
                        let k = 1.0 - reveal;
                        [a[0] * k, a[1] * k, a[2] * k, a[3] * k]
                    }
                    2 => [a[0] * reveal, a[1] * reveal, a[2] * reveal, a[3] * reveal],
                    3 => {
                        if let Some(bv) = other {
                            let b = bv.pixels[idx];
                            [
                                a[0] + (b[0] - a[0]) * reveal,
                                a[1] + (b[1] - a[1]) * reveal,
                                a[2] + (b[2] - a[2]) * reveal,
                                a[3] + (b[3] - a[3]) * reveal,
                            ]
                        } else {
                            a
                        }
                    }
                    _ => a,
                };

                let band = (1.0 - ((sector - t).abs() / (feather * 1.4)).clamp(0.0, 1.0)) * env;
                if band > 1e-4 && edge_glow > 1e-4 {
                    let fx = linear_to_srgb([
                        glow_lin[0] * band * edge_glow,
                        glow_lin[1] * band * edge_glow,
                        glow_lin[2] * band * edge_glow,
                    ]);
                    out = composite_optical_premul(out, fx, BlendMode::Screen, 1.0, 1.0);
                }
                pixels[idx] = out;
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 6. VAMPIRE Dissolve Transition (ABI 2)
// ---------------------------------------------------------------------------

pub struct DissolveTransition;

static DISSOLVE_PARAMS: &[ParamDef] = &[
    ParamDef::slider("progress", "Progress (%)", 50.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::popup("style", "Dissolve Curve", DISSOLVE_STYLES, 1),
    ParamDef::slider("softness", "Threshold Softness", 0.16, 0.01, 0.8, 0.02, 0.5, 2),
    ParamDef::slider("noise_scale", "Organic Burn Scale", 8.0, 1.0, 40.0, 1.0, 25.0, 1),
    ParamDef::color("burn_color", "Burn / Film Tint", [1.0, 0.45, 0.14, 1.0]),
    ParamDef::slider("slow_in", "Slow In", 0.2, 0.0, 0.95, 0.0, 0.9, 2),
    ParamDef::slider("slow_out", "Slow Out", 0.2, 0.0, 0.95, 0.0, 0.9, 2),
    ParamDef::popup("mode", "Transition Mode", TRANS_MODES, 1),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static DISSOLVE_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.transition.dissolve",
    name: "VAMPIRE Dissolve",
    category: CAT_TRANSITION,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Optical linear, filmic additive dip, luma key, and turbulent burn dissolve transitions.",
    abi_version: 2,
    params: DISSOLVE_PARAMS,
};

impl VampireEffect for DissolveTransition {
    fn manifest(&self) -> &'static EffectManifest {
        &DISSOLVE_MANIFEST
    }

    fn render(
        &self,
        ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let raw_prog = r.f32_clamped(50.0, 0.0, 100.0) / 100.0;
        let style = r.index(1);
        let softness = r.f32_clamped(0.16, 0.01, 1.0);
        let n_scale = r.f32_clamped(8.0, 0.5, 60.0);
        let burn_col = r.color([1.0, 0.45, 0.14, 1.0]);
        let slow_in = r.f32_clamped(0.2, 0.0, 0.95);
        let slow_out = r.f32_clamped(0.2, 0.0, 0.95);
        let mode = r.index(1);
        let enabled = r.bool(true);

        if !enabled {
            return Ok(());
        }

        let t = shape_transition_progress(raw_prog, slow_in, slow_out);
        let env = midpoint_peak_envelope(t, 1.1);
        let w = ctx.frame.width;
        let h = ctx.frame.height;
        let wf = w.max(1) as f32;
        let hf = h.max(1) as f32;
        let other = ctx.secondary.or(ctx.next);
        let burn_lin = srgb_to_linear([burn_col[0], burn_col[1], burn_col[2]]);

        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                let a = pixels[idx];
                let (a_rgb, a_alp) = unpremul(a);
                let b_px = other.map(|bv| bv.pixels[idx]).unwrap_or([0.0; 4]);

                let local_t = match style {
                    2 => {
                        // Luma key dissolve
                        let y_val = luma(a_rgb);
                        let thresh = t * (1.0 + softness) - softness * 0.5;
                        ((thresh - y_val) / softness + 0.5).clamp(0.0, 1.0)
                    }
                    3 => {
                        // Turbulent organic burn
                        let n = value_noise_2d(x as f32 / wf * n_scale, y as f32 / hf * n_scale, 303);
                        let edge = ((t * (1.0 + softness) - n) / softness + 0.5).clamp(0.0, 1.0);
                        edge * edge * (3.0 - 2.0 * edge)
                    }
                    _ => t,
                };

                let mut res = match mode {
                    1 => {
                        let k = 1.0 - local_t;
                        [a[0] * k, a[1] * k, a[2] * k, a[3] * k]
                    }
                    2 => [a[0] * local_t, a[1] * local_t, a[2] * local_t, a[3] * local_t],
                    3 => {
                        if style == 1 {
                            // Filmic additive optical mix in linear light
                            let a_lin = srgb_to_linear(a_rgb);
                            let (b_rgb, b_alp) = unpremul(b_px);
                            let b_lin = srgb_to_linear(b_rgb);
                            let wa = (1.0 - local_t * 0.85).max(0.0);
                            let wb = (local_t * 1.15).min(1.0);
                            let mix_lin = [
                                a_lin[0] * a_alp * wa + b_lin[0] * b_alp * wb,
                                a_lin[1] * a_alp * wa + b_lin[1] * b_alp * wb,
                                a_lin[2] * a_alp * wa + b_lin[2] * b_alp * wb,
                            ];
                            let alpha = (a_alp * (1.0 - local_t) + b_alp * local_t).clamp(0.0, 1.0);
                            premul(linear_to_srgb(mix_lin), alpha)
                        } else {
                            [
                                a[0] + (b_px[0] - a[0]) * local_t,
                                a[1] + (b_px[1] - a[1]) * local_t,
                                a[2] + (b_px[2] - a[2]) * local_t,
                                a[3] + (b_px[3] - a[3]) * local_t,
                            ]
                        }
                    }
                    _ => {
                        // Pulse Over Layer
                        if style == 1 {
                            let dip = 1.0 + env * 0.75;
                            let l = srgb_to_linear(a_rgb);
                            premul(linear_to_srgb([l[0] * dip, l[1] * dip, l[2] * dip]), a_alp)
                        } else {
                            let k = 1.0 - local_t * 0.6 * env;
                            [a[0] * k, a[1] * k, a[2] * k, a[3]]
                        }
                    }
                };

                if style == 3 {
                    let edge_band = (local_t * (1.0 - local_t) * 4.0) * env;
                    if edge_band > 1e-4 {
                        let fx = linear_to_srgb([
                            burn_lin[0] * edge_band * 1.8,
                            burn_lin[1] * edge_band * 1.8,
                            burn_lin[2] * edge_band * 1.8,
                        ]);
                        res = composite_optical_premul(res, fx, BlendMode::Screen, 1.0, 1.0);
                    }
                }
                pixels[idx] = res;
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 7. VAMPIRE Blur Transition (ABI 2)
// ---------------------------------------------------------------------------

pub struct BlurTransition;

static BLUR_TRANS_PARAMS: &[ParamDef] = &[
    ParamDef::slider("progress", "Progress (%)", 50.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("max_blur", "Peak Blur Radius (px)", 44.0, 0.0, 200.0, 0.0, 120.0, 1),
    ParamDef::slider("directional_mix", "Directional Whip Mix", 0.5, 0.0, 1.0, 0.0, 1.0, 2),
    ParamDef::angle("angle", "Whip Direction", 0.0),
    ParamDef::slider("slow_in", "Slow In", 0.2, 0.0, 0.95, 0.0, 0.9, 2),
    ParamDef::slider("slow_out", "Slow Out", 0.2, 0.0, 0.95, 0.0, 0.9, 2),
    ParamDef::popup("mode", "Transition Mode", TRANS_MODES, 3),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static BLUR_TRANS_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.transition.blur",
    name: "VAMPIRE Blur Transition",
    category: CAT_TRANSITION,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Soft-focus whip-blur transition peaking across midpoint with smooth Gaussian + directional smear.",
    abi_version: 2,
    params: BLUR_TRANS_PARAMS,
};

impl VampireEffect for BlurTransition {
    fn manifest(&self) -> &'static EffectManifest {
        &BLUR_TRANS_MANIFEST
    }

    fn render(
        &self,
        ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let raw_prog = r.f32_clamped(50.0, 0.0, 100.0) / 100.0;
        let max_blur = ctx.frame.px(r.f32_clamped(44.0, 0.0, 300.0));
        let dir_mix = r.f32_clamped(0.5, 0.0, 1.0);
        let angle = r.angle(0.0);
        let slow_in = r.f32_clamped(0.2, 0.0, 0.95);
        let slow_out = r.f32_clamped(0.2, 0.0, 0.95);
        let mode = r.index(3);
        let enabled = r.bool(true);

        if !enabled {
            return Ok(());
        }

        let t = shape_transition_progress(raw_prog, slow_in, slow_out);
        let env = midpoint_peak_envelope(t, 1.05);
        blend_base_transition(mode, t, pixels, ctx.secondary.or(ctx.next));

        let cur_r = max_blur * env;
        if cur_r <= 0.15 {
            return Ok(());
        }

        let w = ctx.frame.width;
        let h = ctx.frame.height;
        if dir_mix > 0.02 {
            let mut dir_buf = ctx.pool.acquire(w, h);
            directional_blur_pass(
                FrameSlice::new(w, h, pixels),
                &mut dir_buf.pixels,
                angle,
                cur_r * 1.4,
                15,
                EdgeMode::Mirror,
            );
            if dir_mix < 0.98 {
                let mut g_buf = ctx.pool.acquire(w, h);
                fast_gaussian_blur(
                    FrameSlice::new(w, h, pixels),
                    &mut g_buf.pixels,
                    cur_r * 0.45,
                    cur_r * 0.45,
                    2,
                    EdgeMode::Mirror,
                    ctx.pool,
                );
                for i in 0..pixels.len() {
                    let g = g_buf.pixels[i];
                    let d = dir_buf.pixels[i];
                    pixels[i] = [
                        g[0] + (d[0] - g[0]) * dir_mix,
                        g[1] + (d[1] - g[1]) * dir_mix,
                        g[2] + (d[2] - g[2]) * dir_mix,
                        g[3] + (d[3] - g[3]) * dir_mix,
                    ];
                }
                ctx.pool.release(g_buf);
            } else {
                pixels.copy_from_slice(&dir_buf.pixels);
            }
            ctx.pool.release(dir_buf);
        } else {
            let src_copy = ctx.pool.acquire_copy(w, h, pixels);
            fast_gaussian_blur(
                FrameSlice::new(w, h, &src_copy.pixels),
                pixels,
                cur_r * 0.45,
                cur_r * 0.45,
                2,
                EdgeMode::Mirror,
                ctx.pool,
            );
            ctx.pool.release(src_copy);
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 8. VAMPIRE Distortion Transition (ABI 2)
// ---------------------------------------------------------------------------

pub struct DistortionTransition;

static DISTORT_TRANS_PARAMS: &[ParamDef] = &[
    ParamDef::slider("progress", "Progress (%)", 50.0, 0.0, 100.0, 0.0, 100.0, 1),
    ParamDef::slider("swirl", "Optical Swirl", 2.2, -6.0, 6.0, -4.0, 4.0, 2),
    ParamDef::slider("pinch", "Radial Pinch / Bulge", 0.65, -1.5, 1.5, -1.0, 1.0, 2),
    ParamDef::slider("chroma", "Spectral Dispersion", 0.3, 0.0, 1.5, 0.0, 1.0, 2),
    ParamDef::point("center", "Warp Center", [0.5, 0.5]),
    ParamDef::slider("slow_in", "Slow In", 0.2, 0.0, 0.95, 0.0, 0.9, 2),
    ParamDef::slider("slow_out", "Slow Out", 0.2, 0.0, 0.95, 0.0, 0.9, 2),
    ParamDef::popup("mode", "Transition Mode", TRANS_MODES, 3),
    ParamDef::checkbox("enabled", "Enable Effect", true),
];

pub static DISTORT_TRANS_MANIFEST: EffectManifest = EffectManifest {
    id: "com.vampire.vfx.transition.distortion",
    name: "VAMPIRE Distortion Transition",
    category: CAT_TRANSITION,
    version: "1.0.0",
    author: "Project VAMPIRE",
    description: "Swirl and radial warp transition with midpoint velocity peak and chromatic fringe separation.",
    abi_version: 2,
    params: DISTORT_TRANS_PARAMS,
};

impl VampireEffect for DistortionTransition {
    fn manifest(&self) -> &'static EffectManifest {
        &DISTORT_TRANS_MANIFEST
    }

    fn render(
        &self,
        ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32> {
        let mut r = FlatReader::new(params);
        let raw_prog = r.f32_clamped(50.0, 0.0, 100.0) / 100.0;
        let swirl = r.f32_clamped(2.2, -10.0, 10.0);
        let pinch = r.f32_clamped(0.65, -2.0, 2.0);
        let chroma = r.f32_clamped(0.3, 0.0, 2.0);
        let center = r.point([ctx.frame.width as f32 * 0.5, ctx.frame.height as f32 * 0.5]);
        let slow_in = r.f32_clamped(0.2, 0.0, 0.95);
        let slow_out = r.f32_clamped(0.2, 0.0, 0.95);
        let mode = r.index(3);
        let enabled = r.bool(true);

        if !enabled {
            return Ok(());
        }

        let t = shape_transition_progress(raw_prog, slow_in, slow_out);
        let env = midpoint_peak_envelope(t, 1.0);
        let w = ctx.frame.width;
        let h = ctx.frame.height;
        let norm_r = (w as f32).min(h as f32).max(1.0) * 0.5;
        let other = ctx.secondary.or(ctx.next);
        let src_a = ctx.pool.acquire_copy(w, h, pixels);
        let view_a = FrameSlice::new(w, h, &src_a.pixels);

        let twist_a = swirl * env;
        let twist_b = -swirl * env;
        let pinch_amt = pinch * env;
        let c_disp = chroma * env * 0.08;

        for y in 0..h {
            let dy = (y as f32 - center[1]) / norm_r;
            for x in 0..w {
                let dx = (x as f32 - center[0]) / norm_r;
                let dist = dx.hypot(dy);
                let fall = clamp01(1.0 - dist * 0.72);
                let fall2 = fall * fall;

                let sample_warped = |view: FrameSlice<'_>, twist: f32| -> [f32; 4] {
                    let radial = 1.0 - pinch_amt * fall2 * 0.55;
                    let ang = twist * fall2;
                    let sample_ch = |k: f32| {
                        let a_k = ang * (1.0 + k * c_disp * 2.5);
                        let (s, c) = a_k.sin_cos();
                        let rk = radial * (1.0 + k * c_disp);
                        let wx = center[0] + (dx * c - dy * s) * rk * norm_r;
                        let wy = center[1] + (dx * s + dy * c) * rk * norm_r;
                        view.sample_bilinear(wx, wy, EdgeMode::Mirror)
                    };
                    if c_disp > 1e-4 {
                        let pr = sample_ch(1.0);
                        let pg = sample_ch(0.0);
                        let pb = sample_ch(-1.0);
                        [pr[0], pg[1], pb[2], pg[3]]
                    } else {
                        sample_ch(0.0)
                    }
                };

                let pa = sample_warped(view_a, twist_a);
                let idx = y * w + x;
                pixels[idx] = match mode {
                    1 => {
                        let k = 1.0 - t;
                        [pa[0] * k, pa[1] * k, pa[2] * k, pa[3] * k]
                    }
                    2 => [pa[0] * t, pa[1] * t, pa[2] * t, pa[3] * t],
                    3 => {
                        if let Some(vb) = other {
                            let pb = sample_warped(vb, twist_b);
                            [
                                pa[0] + (pb[0] - pa[0]) * t,
                                pa[1] + (pb[1] - pa[1]) * t,
                                pa[2] + (pb[2] - pa[2]) * t,
                                pa[3] + (pb[3] - pa[3]) * t,
                            ]
                        } else {
                            pa
                        }
                    }
                    _ => pa,
                };
            }
        }

        ctx.pool.release(src_a);
        Ok(())
    }
}
