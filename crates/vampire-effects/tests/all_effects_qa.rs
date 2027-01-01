use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use vampire_core::{BufferPool, FrameCtx, FrameSlice};
use vampire_effects::{EffectRenderCtx, all_effects, find_effect};
use vampire_params::{EffectManifest, ParamKind};
use vampire_presets::{builtin_presets, to_effectcraft_preset_json};

fn make_rich_plate(w: usize, h: usize, variant: f32) -> Vec<[f32; 4]> {
    let mut px = vec![[0.0f32; 4]; w * h];
    for y in 0..h {
        let ny = y as f32 / h.max(1) as f32;
        for x in 0..w {
            let nx = x as f32 / w.max(1) as f32;
            // Transparent outer border (8%) to validate premultiplied alpha preservation
            if nx < 0.08 || nx > 0.92 || ny < 0.08 || ny > 0.92 {
                px[y * w + x] = [0.0, 0.0, 0.0, 0.0];
                continue;
            }
            let cx = nx - 0.5;
            let cy = ny - 0.5;
            let dist = cx.hypot(cy);
            let mut r = 0.12 + 0.25 * nx + 0.08 * (nx * 18.0 + variant).sin().max(0.0);
            let mut g = 0.11 + 0.22 * ny + 0.08 * (ny * 18.0 - variant).cos().max(0.0);
            let mut b = 0.20 + 0.18 * (1.0 - nx);

            // High-contrast HDR hotspot core
            if dist < 0.16 {
                r = 1.45;
                g = 0.92;
                b = 0.52;
            } else if (nx - 0.28).abs() < 0.05 && (ny - 0.5).abs() < 0.22 {
                // Saturated electric neon cyan bar
                r = 0.12;
                g = 0.95;
                b = 1.30;
            } else if ((x / 12 + y / 12) % 2) == 0 && nx > 0.68 {
                // High-frequency checkerboard pattern for edge/blur/distortion verification
                r = 0.92;
                g = 0.88;
                b = 0.84;
            }
            px[y * w + x] = [r, g, b, 1.0];
        }
    }
    px
}

fn assert_finite_premul(px: &[[f32; 4]], label: &str) {
    for (idx, p) in px.iter().enumerate() {
        for c in 0..4 {
            assert!(
                p[c].is_finite(),
                "{label}: non-finite channel {c} at px {idx}: {:?}",
                p
            );
            assert!(
                p[c] >= -1e-4,
                "{label}: negative channel {c} at px {idx}: {:?}",
                p
            );
        }
        assert!(
            p[3] <= 1.0005,
            "{label}: alpha > 1 at px {idx}: {:?}",
            p
        );
    }
}

fn extreme_flat_params(manifest: &EffectManifest, w: usize, h: usize, maximize: bool) -> Vec<f64> {
    let mut flat = Vec::with_capacity(manifest.total_flat_slots());
    for p in manifest.params {
        match p.kind {
            ParamKind::Slider { min, max, .. } => {
                if p.id == "enabled" {
                    flat.push(1.0);
                } else {
                    flat.push(if maximize { max } else { min });
                }
            }
            ParamKind::Angle { .. } => flat.push(if maximize { 359.0 } else { -359.0 }),
            ParamKind::Checkbox { .. } => {
                flat.push(if p.id == "enabled" { 1.0 } else if maximize { 1.0 } else { 0.0 });
            }
            ParamKind::Popup { options, .. } => {
                flat.push(if maximize && !options.is_empty() {
                    (options.len() - 1) as f64
                } else {
                    0.0
                });
            }
            ParamKind::Point { .. } => {
                flat.push(if maximize { w as f64 * 0.9 } else { w as f64 * 0.1 });
                flat.push(if maximize { h as f64 * 0.9 } else { h as f64 * 0.1 });
            }
            ParamKind::Color { .. } => {
                if maximize {
                    flat.extend_from_slice(&[1.0, 0.9, 0.8, 1.0]);
                } else {
                    flat.extend_from_slice(&[0.05, 0.05, 0.05, 1.0]);
                }
            }
        }
    }
    flat
}

fn apply_step_params(manifest: &EffectManifest, w: usize, h: usize, overrides: &BTreeMap<String, Value>) -> Vec<f64> {
    let mut flat = Vec::with_capacity(manifest.total_flat_slots());
    for p in manifest.params {
        let ov = overrides.get(p.id);
        match p.kind {
            ParamKind::Slider { default, .. } => {
                flat.push(ov.and_then(|v| v.as_f64()).unwrap_or(default));
            }
            ParamKind::Angle { default } => {
                flat.push(ov.and_then(|v| v.as_f64()).unwrap_or(default));
            }
            ParamKind::Checkbox { default } => {
                let b = ov.and_then(|v| v.as_bool()).unwrap_or(default);
                flat.push(if b { 1.0 } else { 0.0 });
            }
            ParamKind::Popup { default, .. } => {
                flat.push(ov.and_then(|v| v.as_f64()).unwrap_or(default as f64));
            }
            ParamKind::Point { default } => {
                if let Some(arr) = ov.and_then(|v| v.as_array()) {
                    flat.push(arr.first().and_then(|x| x.as_f64()).unwrap_or(default[0]) * w as f64);
                    flat.push(arr.get(1).and_then(|x| x.as_f64()).unwrap_or(default[1]) * h as f64);
                } else {
                    flat.push(default[0] * w as f64);
                    flat.push(default[1] * h as f64);
                }
            }
            ParamKind::Color { default } => {
                if let Some(arr) = ov.and_then(|v| v.as_array()) {
                    for i in 0..4 {
                        flat.push(arr.get(i).and_then(|x| x.as_f64()).unwrap_or(default[i]));
                    }
                } else {
                    flat.extend_from_slice(&default);
                }
            }
        }
    }
    flat
}

#[test]
fn qa_inventory_exact_54_effects_and_categories() {
    let effects = all_effects();
    assert_eq!(effects.len(), 54, "expected exact 54 VAMPIRE effects across A-F");

    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    let mut cat_counts: BTreeMap<&str, usize> = BTreeMap::new();

    for fx in &effects {
        let m = fx.manifest();
        assert!(m.id.starts_with("com.vampire.vfx."), "bad prefix: {}", m.id);
        assert!(m.name.starts_with("VAMPIRE "), "bad display name: {}", m.name);
        assert!(ids.insert(m.id), "duplicate effect ID: {}", m.id);
        assert!(names.insert(m.name), "duplicate effect name: {}", m.name);
        *cat_counts.entry(m.category).or_insert(0) += 1;
        let json = m.to_manifest_json();
        assert!(json.contains(m.id) && json.contains("\"params\":["), "invalid JSON for {}", m.id);
    }

    assert_eq!(cat_counts.get("VAMPIRE Light & Glow").copied(), Some(10));
    assert_eq!(cat_counts.get("VAMPIRE Blur & Focus").copied(), Some(9));
    assert_eq!(cat_counts.get("VAMPIRE Distortion").copied(), Some(9));
    assert_eq!(cat_counts.get("VAMPIRE Stylization").copied(), Some(10));
    assert_eq!(cat_counts.get("VAMPIRE Cinematic").copied(), Some(8));
    assert_eq!(cat_counts.get("VAMPIRE Transitions").copied(), Some(8));
}

#[test]
fn qa_all_54_effects_resolutions_aspects_alpha_extremes_and_determinism() {
    let effects = all_effects();
    let mut pool = BufferPool::new();

    for fx in &effects {
        let m = fx.manifest();

        // 1. Multiple resolutions & aspect ratios + scale 0.5 resolution independence
        for &(w, h, scale) in &[
            (256usize, 144usize, 1.0f64),
            (144usize, 256usize, 1.0f64),
            (192usize, 192usize, 1.0f64),
            (160usize, 90usize, 0.5f64),
        ] {
            let base = make_rich_plate(w, h, 0.0);
            let prev = make_rich_plate(w, h, -0.35);
            let next = make_rich_plate(w, h, 0.65);

            let mut buf1 = base.clone();
            let mut buf2 = base.clone();
            let params = m.default_flat_params(w, h);
            assert_eq!(params.len(), m.total_flat_slots(), "slot count mismatch on {}", m.id);

            let mut fctx = FrameCtx::new(w, h, 0.85, scale);
            fctx.has_prev = true;
            fctx.has_next = true;
            let mut ctx1 = EffectRenderCtx {
                frame: fctx,
                prev: Some(FrameSlice::new(w, h, &prev)),
                next: Some(FrameSlice::new(w, h, &next)),
                secondary: Some(FrameSlice::new(w, h, &next)),
                pool: &mut pool,
            };
            fx.render(&mut ctx1, &params, &mut buf1)
                .unwrap_or_else(|e| panic!("render failed {} at {w}x{h}: {e}", m.id));
            assert_finite_premul(&buf1, m.id);

            // Bit-identical determinism check
            let mut ctx2 = EffectRenderCtx {
                frame: fctx,
                prev: Some(FrameSlice::new(w, h, &prev)),
                next: Some(FrameSlice::new(w, h, &next)),
                secondary: Some(FrameSlice::new(w, h, &next)),
                pool: &mut pool,
            };
            fx.render(&mut ctx2, &params, &mut buf2).expect("replay must succeed");
            assert_eq!(buf1, buf2, "effect {} is non-deterministic at t=0.85", m.id);

            // Verify actual visible effect modification at default settings
            let diff: f32 = buf1
                .iter()
                .zip(base.iter())
                .map(|(a, b)| {
                    (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs() + (a[3] - b[3]).abs()
                })
                .sum();
            assert!(
                diff > 0.25,
                "effect {} at {w}x{h} (scale={scale}) produced negligible change ({diff})",
                m.id
            );
        }

        // 2. Pure transparent frame sanity (zero NaN / inf / negative)
        let (tw, th) = (128usize, 128usize);
        let mut trans = vec![[0.0f32; 4]; tw * th];
        let trans_other = vec![[0.0f32; 4]; tw * th];
        let params = m.default_flat_params(tw, th);
        let fctx = FrameCtx::new(tw, th, 0.5, 1.0);
        let mut ctx_t = EffectRenderCtx {
            frame: fctx,
            prev: Some(FrameSlice::new(tw, th, &trans_other)),
            next: Some(FrameSlice::new(tw, th, &trans_other)),
            secondary: Some(FrameSlice::new(tw, th, &trans_other)),
            pool: &mut pool,
        };
        fx.render(&mut ctx_t, &params, &mut trans).expect("transparent frame must succeed");
        assert_finite_premul(&trans, &format!("{}:transparent", m.id));

        // 3. Extreme min & max parameter bounds
        for maximize in [false, true] {
            let mut ext_buf = make_rich_plate(128, 128, 0.2);
            let ext_other = make_rich_plate(128, 128, 0.7);
            let ext_params = extreme_flat_params(m, 128, 128, maximize);
            let mut ctx_e = EffectRenderCtx {
                frame: fctx,
                prev: Some(FrameSlice::new(128, 128, &ext_other)),
                next: Some(FrameSlice::new(128, 128, &ext_other)),
                secondary: Some(FrameSlice::new(128, 128, &ext_other)),
                pool: &mut pool,
            };
            fx.render(&mut ctx_e, &ext_params, &mut ext_buf)
                .unwrap_or_else(|e| panic!("extreme max={maximize} failed on {}: {e}", m.id));
            assert_finite_premul(&ext_buf, &format!("{}:extreme_{maximize}", m.id));
        }
    }
}

#[test]
fn qa_all_10_presets_match_manifests_and_render_stacks() {
    let presets = builtin_presets();
    assert_eq!(presets.len(), 10, "expected all 10 required presets");

    let mut pool = BufferPool::new();
    let (w, h) = (256usize, 144usize);

    for preset in &presets {
        assert!(!preset.steps.is_empty(), "preset {} has no steps", preset.name);
        let ec_json = to_effectcraft_preset_json(preset);
        assert_eq!(ec_json["effectcraftAnimationPreset"], 4);

        let base = make_rich_plate(w, h, 0.0);
        let next = make_rich_plate(w, h, 0.8);
        let mut buf = base.clone();

        for step in &preset.steps {
            let fx = find_effect(&step.effect_id).unwrap_or_else(|| {
                panic!("preset {} references unknown effect {}", preset.name, step.effect_id)
            });
            let m = fx.manifest();
            let valid_ids: HashSet<&str> = m.params.iter().map(|p| p.id).collect();
            for p_id in step.params.keys() {
                assert!(
                    valid_ids.contains(p_id.as_str()),
                    "preset {} references unknown param '{}' on '{}'",
                    preset.name,
                    p_id,
                    m.id
                );
            }

            let flat = apply_step_params(m, w, h, &step.params);
            let mut fctx = FrameCtx::new(w, h, 0.5, 1.0);
            fctx.has_prev = true;
            fctx.has_next = true;
            let mut ctx = EffectRenderCtx {
                frame: fctx,
                prev: Some(FrameSlice::new(w, h, &base)),
                next: Some(FrameSlice::new(w, h, &next)),
                secondary: Some(FrameSlice::new(w, h, &next)),
                pool: &mut pool,
            };
            fx.render(&mut ctx, &flat, &mut buf).expect("preset stack step failed");
        }

        assert_finite_premul(&buf, &preset.name);
        let diff: f32 = buf
            .iter()
            .zip(base.iter())
            .map(|(a, b)| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs())
            .sum();
        assert!(diff > 1.0, "preset {} had negligible output ({diff})", preset.name);
    }
}
