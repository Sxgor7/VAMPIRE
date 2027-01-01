//! Portable VAMPIRE Preset Library & EffectCraft `.ecpreset` v4 generator.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresetEffectStep {
    pub effect_id: String,
    pub display_name: String,
    pub enabled: bool,
    pub params: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VampirePreset {
    pub id: String,
    pub name: String,
    pub category: String,
    pub tags: Vec<String>,
    pub description: String,
    pub steps: Vec<PresetEffectStep>,
}

fn step(
    effect_id: &str,
    display_name: &str,
    pairs: Vec<(&str, Value)>,
) -> PresetEffectStep {
    let mut params = BTreeMap::new();
    for (k, v) in pairs {
        params.insert(k.to_string(), v);
    }
    PresetEffectStep {
        effect_id: effect_id.to_string(),
        display_name: display_name.to_string(),
        enabled: true,
        params,
    }
}

/// Returns all 10 required flagship VAMPIRE presets, completely editable.
pub fn builtin_presets() -> Vec<VampirePreset> {
    vec![
        VampirePreset {
            id: "vampire.preset.cinematic_glow".into(),
            name: "Cinematic Glow".into(),
            category: "Light & Glow".into(),
            tags: vec!["cinematic".into(), "glow".into(), "warm".into()],
            description: "Warm Hollywood highlight bloom with subtle chromatic RGB dispersion.".into(),
            steps: vec![step(
                "com.vampire.vfx.light.advanced_glow",
                "VAMPIRE Advanced Glow",
                vec![
                    ("threshold", 0.55.into()),
                    ("intensity", 1.85.into()),
                    ("radius", 48.0.into()),
                    ("spread", 1.25.into()),
                    ("color", serde_json::json!([1.0, 0.91, 0.78, 1.0])),
                    ("saturation", 1.15.into()),
                    ("blend_mode", 1.into()),
                ],
            )],
        },
        VampirePreset {
            id: "vampire.preset.dreamy_bloom".into(),
            name: "Dreamy Bloom".into(),
            category: "Light & Glow".into(),
            tags: vec!["dreamy".into(), "bloom".into(), "soft".into()],
            description: "Soft pastel highlight bloom paired with gentle halation wrap.".into(),
            steps: vec![
                step(
                    "com.vampire.vfx.light.cinematic_bloom",
                    "VAMPIRE Cinematic Bloom",
                    vec![
                        ("threshold", 0.42.into()),
                        ("knee", 0.45.into()),
                        ("intensity", 1.4.into()),
                        ("radius", 64.0.into()),
                        ("tint", serde_json::json!([1.0, 0.88, 0.95, 1.0])),
                        ("warmth", 0.18.into()),
                    ],
                ),
                step(
                    "com.vampire.vfx.light.soft_light",
                    "VAMPIRE Soft Light",
                    vec![("radius", 18.0.into()), ("mix", 28.0.into())],
                ),
            ],
        },
        VampirePreset {
            id: "vampire.preset.cyberpunk_neon".into(),
            name: "Cyberpunk Neon".into(),
            category: "Light & Glow".into(),
            tags: vec!["neon".into(), "cyberpunk".into(), "magenta".into(), "cyan".into()],
            description: "Electric magenta-violet neon edge bloom with subtle lateral chromatic split.".into(),
            steps: vec![
                step(
                    "com.vampire.vfx.light.neon_glow",
                    "VAMPIRE Neon Glow",
                    vec![
                        ("threshold", 0.45.into()),
                        ("intensity", 2.2.into()),
                        ("radius", 42.0.into()),
                        ("primary_color", serde_json::json!([1.0, 0.12, 0.55, 1.0])),
                        ("fringe_color", serde_json::json!([0.18, 0.82, 1.0, 1.0])),
                        ("saturation", 1.4.into()),
                    ],
                ),
                step(
                    "com.vampire.vfx.distort.chromatic_aberration",
                    "VAMPIRE Chromatic Aberration",
                    vec![("radial_amount", 12.0.into()), ("mix", 75.0.into())],
                ),
            ],
        },
        VampirePreset {
            id: "vampire.preset.anamorphic_streak".into(),
            name: "Anamorphic Streak".into(),
            category: "Light & Glow".into(),
            tags: vec!["anamorphic".into(), "streak".into(), "sci-fi".into()],
            description: "Crisp horizontal cyan-blue anamorphic streaks with wide specular flare.".into(),
            steps: vec![
                step(
                    "com.vampire.vfx.light.streaks",
                    "VAMPIRE Streaks",
                    vec![
                        ("threshold", 0.65.into()),
                        ("length", 95.0.into()),
                        ("angle", 0.0.into()),
                        ("intensity", 2.1.into()),
                        ("color", serde_json::json!([0.38, 0.72, 1.0, 1.0])),
                    ],
                ),
                step(
                    "com.vampire.vfx.cinematic.vignette",
                    "VAMPIRE Cinematic Vignette",
                    vec![("amount", 38.0.into()), ("radius", 0.82.into())],
                ),
            ],
        },
        VampirePreset {
            id: "vampire.preset.vintage_film".into(),
            name: "Vintage Film".into(),
            category: "Cinematic".into(),
            tags: vec!["film".into(), "vintage".into(), "35mm".into()],
            description: "35mm celluloid look with warm exposure, organic grain, subtle damage, and gate vignette.".into(),
            steps: vec![
                step(
                    "com.vampire.vfx.cinematic.exposure",
                    "VAMPIRE Exposure",
                    vec![
                        ("exposure_ev", 0.15.into()),
                        ("contrast", 1.12.into()),
                        ("saturation", 0.88.into()),
                        ("temperature", 0.22.into()),
                    ],
                ),
                step(
                    "com.vampire.vfx.stylize.film_grain",
                    "VAMPIRE Film Grain",
                    vec![("amount", 32.0.into()), ("size", 1.35.into())],
                ),
                step(
                    "com.vampire.vfx.cinematic.film_damage",
                    "VAMPIRE Film Damage",
                    vec![
                        ("scratches", 28.0.into()),
                        ("dust", 35.0.into()),
                        ("flicker", 12.0.into()),
                        ("mix", 65.0.into()),
                    ],
                ),
                step(
                    "com.vampire.vfx.cinematic.vignette",
                    "VAMPIRE Cinematic Vignette",
                    vec![("amount", 45.0.into()), ("softness", 0.55.into())],
                ),
            ],
        },
        VampirePreset {
            id: "vampire.preset.analog_vhs".into(),
            name: "Analog VHS".into(),
            category: "Stylization".into(),
            tags: vec!["vhs".into(), "retro".into(), "tape".into()],
            description: "1990s magnetic tape look with chroma bleed, scanlines, tracking jitter, and head-switching noise.".into(),
            steps: vec![
                step(
                    "com.vampire.vfx.stylize.vhs",
                    "VAMPIRE VHS",
                    vec![
                        ("tracking_error", 45.0.into()),
                        ("tape_noise", 35.0.into()),
                        ("chroma_bleed", 55.0.into()),
                        ("scanlines", 45.0.into()),
                    ],
                ),
                step(
                    "com.vampire.vfx.cinematic.color_bleed",
                    "VAMPIRE Color Bleed",
                    vec![("distance", 10.0.into()), ("mix", 50.0.into())],
                ),
            ],
        },
        VampirePreset {
            id: "vampire.preset.dream_sequence".into(),
            name: "Dream Sequence".into(),
            category: "Blur & Focus".into(),
            tags: vec!["dream".into(), "halation".into(), "soft".into()],
            description: "Ethereal selective focus vignette paired with soft bloom and gentle radial shimmer.".into(),
            steps: vec![
                step(
                    "com.vampire.vfx.blur.selective_focus",
                    "VAMPIRE Selective Focus",
                    vec![
                        ("mode", 1.into()),
                        ("focal_size", 0.42.into()),
                        ("blur_radius", 14.0.into()),
                    ],
                ),
                step(
                    "com.vampire.vfx.light.soft_light",
                    "VAMPIRE Soft Light",
                    vec![
                        ("radius", 26.0.into()),
                        ("warmth", 0.25.into()),
                        ("mix", 52.0.into()),
                    ],
                ),
            ],
        },
        VampirePreset {
            id: "vampire.preset.atmospheric_light".into(),
            name: "Atmospheric Light".into(),
            category: "Cinematic".into(),
            tags: vec!["atmosphere".into(), "haze".into(), "rays".into()],
            description: "Volumetric light rays streaming through misty atmospheric depth haze.".into(),
            steps: vec![
                step(
                    "com.vampire.vfx.light.light_rays",
                    "VAMPIRE Light Rays",
                    vec![
                        ("threshold", 0.52.into()),
                        ("length", 68.0.into()),
                        ("brightness", 1.55.into()),
                        ("color", serde_json::json!([1.0, 0.94, 0.84, 1.0])),
                    ],
                ),
                step(
                    "com.vampire.vfx.cinematic.atmospheric_haze",
                    "VAMPIRE Atmospheric Haze",
                    vec![
                        ("density", 36.0.into()),
                        ("haze_color", serde_json::json!([0.62, 0.72, 0.88, 1.0])),
                    ],
                ),
            ],
        },
        VampirePreset {
            id: "vampire.preset.music_video_glitch".into(),
            name: "Music Video Glitch".into(),
            category: "Stylization".into(),
            tags: vec!["glitch".into(), "music-video".into(), "rgb".into()],
            description: "High-energy slice tears, RGB channel split, chromatic prism, and edge glow.".into(),
            steps: vec![
                step(
                    "com.vampire.vfx.stylize.glitch",
                    "VAMPIRE Glitch",
                    vec![
                        ("intensity", 58.0.into()),
                        ("slice_tears", 65.0.into()),
                        ("rgb_shift", 48.0.into()),
                    ],
                ),
                step(
                    "com.vampire.vfx.stylize.rgb_split",
                    "VAMPIRE RGB Split",
                    vec![("amount", 14.0.into()), ("angle", 12.0.into())],
                ),
            ],
        },
        VampirePreset {
            id: "vampire.preset.dramatic_flash".into(),
            name: "Dramatic Flash".into(),
            category: "Transition".into(),
            tags: vec!["flash".into(), "transition".into(), "impact".into()],
            description: "Overbright filmic exposure flash transition with peak bloom and directional blur.".into(),
            steps: vec![
                step(
                    "com.vampire.vfx.transition.flash",
                    "VAMPIRE Flash Transition",
                    vec![
                        ("progress", 50.0.into()),
                        ("peak_brightness", 3.2.into()),
                        ("glow_radius", 55.0.into()),
                        ("flash_color", serde_json::json!([1.0, 0.94, 0.88, 1.0])),
                    ],
                ),
            ],
        },
    ]
}

/// Converts a `VampirePreset` into an EffectCraft `.ecpreset` format-4 JSON document.
pub fn to_effectcraft_preset_json(preset: &VampirePreset) -> Value {
    let mut properties = Vec::new();
    for s in &preset.steps {
        for (param_id, val) in &s.params {
            let typed_val = match val {
                Value::Bool(b) => serde_json::json!({ "t": "Bool", "v": b }),
                Value::Number(n) => {
                    let is_enum = matches!(
                        param_id.as_str(),
                        "blend_mode"
                            | "mode"
                            | "show"
                            | "edge_mode"
                            | "quality"
                            | "iris_shape"
                            | "map_source"
                            | "waveform"
                            | "aspect_preset"
                            | "style"
                            | "curve_mode"
                            | "palette_mode"
                            | "metric"
                            | "direction"
                            | "channel"
                            | "pattern"
                            | "dot_shape"
                    );
                    if is_enum {
                        serde_json::json!({ "t": "Enum", "v": n.as_i64().unwrap_or(0) })
                    } else {
                        serde_json::json!({ "t": "Scalar", "v": n.as_f64().unwrap_or(0.0) })
                    }
                }
                Value::Array(arr) if arr.len() == 4 => {
                    serde_json::json!({ "t": "Color", "v": arr })
                }
                Value::Array(arr) if arr.len() == 2 => {
                    serde_json::json!({ "t": "Vec2", "v": arr })
                }
                other => serde_json::json!({ "t": "Scalar", "v": other }),
            };
            properties.push(serde_json::json!({
                "expression": null,
                "keys": [],
                "path": format!("effects/{}/{}", s.effect_id, param_id),
                "value": typed_val
            }));
        }
    }

    serde_json::json!({
        "effectcraftAnimationPreset": 4,
        "name": preset.name,
        "effects": preset.steps.iter().map(|s| serde_json::json!({
            "effect": s.effect_id,
            "name": s.display_name,
            "enabled": s.enabled
        })).collect::<Vec<_>>(),
        "properties": properties,
        "textAnimators": []
    })
}
