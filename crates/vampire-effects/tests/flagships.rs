use vampire_core::{BufferPool, FrameCtx, FrameSlice};
use vampire_effects::{EffectRenderCtx, all_effects, find_effect};
use vampire_presets::{builtin_presets, to_effectcraft_preset_json};

fn make_test_plate(w: usize, h: usize) -> Vec<[f32; 4]> {
    let mut px = vec![[0.0f32; 4]; w * h];
    for y in 0..h {
        let ny = y as f32 / h.max(1) as f32;
        for x in 0..w {
            let nx = x as f32 / w.max(1) as f32;
            // Transparent border frame + bright neon circle + dark background card
            if nx < 0.08 || nx > 0.92 || ny < 0.08 || ny > 0.92 {
                px[y * w + x] = [0.0, 0.0, 0.0, 0.0];
                continue;
            }
            let dx = nx - 0.5;
            let dy = ny - 0.5;
            let d = (dx * dx + dy * dy).sqrt();
            let mut r = 0.08 + 0.14 * nx;
            let mut g = 0.09 + 0.10 * ny;
            let mut b = 0.16;
            if d < 0.18 {
                r = 1.4; // HDR highlight core > 1.0
                g = 0.85;
                b = 0.42;
            } else if ((nx - 0.25).abs() < 0.04) && ((ny - 0.5).abs() < 0.22) {
                r = 0.2;
                g = 0.95;
                b = 1.25;
            }
            px[y * w + x] = [r, g, b, 1.0];
        }
    }
    px
}

fn assert_finite_premul(px: &[[f32; 4]], label: &str) {
    for (idx, p) in px.iter().enumerate() {
        for c in 0..4 {
            assert!(p[c].is_finite(), "{label}: non-finite channel {c} at px {idx}: {:?}", p);
            assert!(p[c] >= 0.0, "{label}: negative channel {c} at px {idx}: {:?}", p);
        }
        assert!(p[3] <= 1.0001, "{label}: alpha > 1 at px {idx}: {:?}", p);
    }
}

#[test]
fn all_registered_effects_render_and_modify_frames() {
    let effects = all_effects();
    assert!(effects.len() >= 7, "expected at least 7 flagship effects");

    let mut pool = BufferPool::new();
    for fx in &effects {
        let m = fx.manifest();
        assert!(!m.id.starts_with("ec."), "id must not use reserved ec. prefix: {}", m.id);
        let json = m.to_manifest_json();
        assert!(json.contains(m.id) && json.contains("\"params\":["));

        for (w, h) in [(320usize, 180usize), (180usize, 320usize)] {
            let base = make_test_plate(w, h);
            let mut buf = base.clone();
            let prev = make_test_plate(w, h);
            let next = make_test_plate(w, h);
            let params = m.default_flat_params(w, h);
            assert_eq!(params.len(), m.total_flat_slots());

            let mut fctx = FrameCtx::new(w, h, 1.25, 1.0);
            fctx.has_prev = true;
            fctx.has_next = true;
            let mut ctx = EffectRenderCtx {
                frame: fctx,
                prev: Some(FrameSlice::new(w, h, &prev)),
                next: Some(FrameSlice::new(w, h, &next)),
                secondary: Some(FrameSlice::new(w, h, &next)),
                pool: &mut pool,
            };

            fx.render(&mut ctx, &params, &mut buf).expect("render must succeed");
            assert_finite_premul(&buf, m.id);

            let diff: f32 = buf
                .iter()
                .zip(base.iter())
                .map(|(a, b)| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs())
                .sum();
            assert!(diff > 1.0, "effect {} produced negligible change ({diff})", m.id);
        }
    }
}

#[test]
fn transparent_pixels_stay_clean_and_stacked_chain_works() {
    let mut pool = BufferPool::new();
    let w = 256;
    let h = 256;
    let mut transparent = vec![[0.0f32; 4]; w * h];
    let blur = find_effect("com.vampire.vfx.blur.gaussian_blur").unwrap();
    let vig = find_effect("com.vampire.vfx.cinematic.vignette").unwrap();
    let glow = find_effect("com.vampire.vfx.light.advanced_glow").unwrap();

    for fx in [&blur, &vig, &glow] {
        let params = fx.manifest().default_flat_params(w, h);
        let mut ctx = EffectRenderCtx {
            frame: FrameCtx::new(w, h, 0.5, 0.5),
            prev: None,
            next: None,
            secondary: None,
            pool: &mut pool,
        };
        fx.render(&mut ctx, &params, &mut transparent).unwrap();
        assert_finite_premul(&transparent, fx.manifest().id);
        // Fully transparent input must remain alpha == 0 for blur, vignette, and zero-energy glow
        let max_a = transparent.iter().map(|p| p[3]).fold(0.0f32, f32::max);
        assert!(max_a < 1e-5, "{} leaked alpha onto blank plate: {max_a}", fx.manifest().id);
    }

    // Multi-effect stack on populated test frame
    let mut stacked = make_test_plate(w, h);
    for fx in [&glow, &blur, &vig] {
        let params = fx.manifest().default_flat_params(w, h);
        let mut ctx = EffectRenderCtx {
            frame: FrameCtx::new(w, h, 0.5, 1.0),
            prev: None,
            next: None,
            secondary: None,
            pool: &mut pool,
        };
        fx.render(&mut ctx, &params, &mut stacked).unwrap();
        assert_finite_premul(&stacked, "stacked");
    }
}

#[test]
fn presets_serialize_to_effectcraft_v4() {
    let presets = builtin_presets();
    assert_eq!(presets.len(), 10);
    for p in &presets {
        let ec = to_effectcraft_preset_json(p);
        assert_eq!(ec["effectcraftAnimationPreset"], 4);
        assert_eq!(ec["name"], p.name);
    }
}
