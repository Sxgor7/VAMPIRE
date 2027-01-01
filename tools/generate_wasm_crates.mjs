#!/usr/bin/env node
/**
 * Generates thin EffectCraft WebAssembly ABI 1/2 plugin crates under plugins/wasm/
 * from all effects registered in `vampire-helper --list-json` (or `vampire-effects`).
 * Also generates the unified `vampire_studio_core` WASM crate for VAMPIRE Studio CPU fallback.
 */
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';

const ROOT = path.resolve(import.meta.dirname, '..');
const HELPER_EXE = path.join(ROOT, 'target', 'x86_64-pc-windows-gnu', 'release', 'vampire-helper.exe');
const WASM_ROOT = path.join(ROOT, 'plugins', 'wasm');

if (!fs.existsSync(HELPER_EXE)) {
  console.error('Missing helper binary:', HELPER_EXE);
  process.exit(1);
}

const manifestsJson = execFileSync(HELPER_EXE, ['--list-json'], { encoding: 'utf8' });
const manifests = JSON.parse(manifestsJson);

// Map effect ID -> Rust struct path in vampire_effects
const STRUCT_MAP = {
  'com.vampire.vfx.light.advanced_glow': { path: 'vampire_effects::light::AdvancedGlow', abi: 1 },
  'com.vampire.vfx.light.cinematic_bloom': { path: 'vampire_effects::light::CinematicBloom', abi: 1 },
  'com.vampire.vfx.light.neon_glow': { path: 'vampire_effects::light::NeonGlow', abi: 1 },
  'com.vampire.vfx.light.light_rays': { path: 'vampire_effects::light::LightRays', abi: 1 },
  'com.vampire.vfx.light.light_leaks': { path: 'vampire_effects::light::LightLeaks', abi: 1 },
  'com.vampire.vfx.light.lens_flare': { path: 'vampire_effects::light::LensFlare', abi: 1 },
  'com.vampire.vfx.light.streaks': { path: 'vampire_effects::light::Streaks', abi: 1 },
  'com.vampire.vfx.light.glare': { path: 'vampire_effects::light::Glare', abi: 1 },
  'com.vampire.vfx.light.starburst': { path: 'vampire_effects::light::Starburst', abi: 1 },
  'com.vampire.vfx.light.soft_light': { path: 'vampire_effects::light::SoftLight', abi: 1 },

  'com.vampire.vfx.blur.gaussian_blur': { path: 'vampire_effects::blur::GaussianBlur', abi: 1 },
  'com.vampire.vfx.blur.directional_blur': { path: 'vampire_effects::blur::DirectionalBlur', abi: 1 },
  'com.vampire.vfx.blur.radial_blur': { path: 'vampire_effects::blur::RadialBlur', abi: 1 },
  'com.vampire.vfx.blur.zoom_blur': { path: 'vampire_effects::blur::ZoomBlur', abi: 1 },
  'com.vampire.vfx.blur.motion_blur': { path: 'vampire_effects::blur::MotionBlur', abi: 2 },
  'com.vampire.vfx.blur.defocus': { path: 'vampire_effects::blur::Defocus', abi: 1 },
  'com.vampire.vfx.blur.bokeh': { path: 'vampire_effects::blur::Bokeh', abi: 1 },
  'com.vampire.vfx.blur.lens_blur': { path: 'vampire_effects::blur::LensBlur', abi: 1 },
  'com.vampire.vfx.blur.selective_focus': { path: 'vampire_effects::blur::SelectiveFocus', abi: 1 },

  'com.vampire.vfx.distort.lens_distortion': { path: 'vampire_effects::distort::LensDistortion', abi: 1 },
  'com.vampire.vfx.distort.wave_distortion': { path: 'vampire_effects::distort::WaveDistortion', abi: 1 },
  'com.vampire.vfx.distort.turbulence': { path: 'vampire_effects::distort::Turbulence', abi: 1 },
  'com.vampire.vfx.distort.heat_haze': { path: 'vampire_effects::distort::HeatHaze', abi: 1 },
  'com.vampire.vfx.distort.ripple': { path: 'vampire_effects::distort::Ripple', abi: 1 },
  'com.vampire.vfx.distort.displacement': { path: 'vampire_effects::distort::Displacement', abi: 1 },
  'com.vampire.vfx.distort.chromatic_aberration': { path: 'vampire_effects::distort::ChromaticAberration', abi: 1 },
  'com.vampire.vfx.distort.fisheye': { path: 'vampire_effects::distort::Fisheye', abi: 1 },
  'com.vampire.vfx.distort.pixel_distortion': { path: 'vampire_effects::distort::PixelDistortion', abi: 1 },

  'com.vampire.vfx.stylize.film_grain': { path: 'vampire_effects::stylize::FilmGrain', abi: 1 },
  'com.vampire.vfx.stylize.vhs': { path: 'vampire_effects::stylize::Vhs', abi: 2 },
  'com.vampire.vfx.stylize.rgb_split': { path: 'vampire_effects::stylize::RgbSplit', abi: 1 },
  'com.vampire.vfx.stylize.glitch': { path: 'vampire_effects::stylize::Glitch', abi: 2 },
  'com.vampire.vfx.stylize.scanlines': { path: 'vampire_effects::stylize::Scanlines', abi: 1 },
  'com.vampire.vfx.stylize.halftone': { path: 'vampire_effects::stylize::Halftone', abi: 1 },
  'com.vampire.vfx.stylize.posterization': { path: 'vampire_effects::stylize::Posterization', abi: 1 },
  'com.vampire.vfx.stylize.edge_detection': { path: 'vampire_effects::stylize::EdgeDetection', abi: 1 },
  'com.vampire.vfx.stylize.sketch': { path: 'vampire_effects::stylize::Sketch', abi: 1 },
  'com.vampire.vfx.stylize.cartoon': { path: 'vampire_effects::stylize::Cartoon', abi: 1 },

  'com.vampire.vfx.cinematic.film_damage': { path: 'vampire_effects::cinematic::FilmDamage', abi: 2 },
  'com.vampire.vfx.cinematic.dust_and_scratches': { path: 'vampire_effects::cinematic::DustAndScratches', abi: 1 },
  'com.vampire.vfx.cinematic.light_flicker': { path: 'vampire_effects::cinematic::LightFlicker', abi: 2 },
  'com.vampire.vfx.cinematic.vignette': { path: 'vampire_effects::cinematic::CinematicVignette', abi: 1 },
  'com.vampire.vfx.cinematic.film_gate': { path: 'vampire_effects::cinematic::FilmGate', abi: 1 },
  'com.vampire.vfx.cinematic.exposure': { path: 'vampire_effects::cinematic::Exposure', abi: 1 },
  'com.vampire.vfx.cinematic.color_bleed': { path: 'vampire_effects::cinematic::ColorBleed', abi: 1 },
  'com.vampire.vfx.cinematic.atmospheric_haze': { path: 'vampire_effects::cinematic::AtmosphericHaze', abi: 1 },

  'com.vampire.vfx.transition.flash': { path: 'vampire_effects::transition::FlashTransition', abi: 2 },
  'com.vampire.vfx.transition.light_sweep': { path: 'vampire_effects::transition::LightSweepTransition', abi: 2 },
  'com.vampire.vfx.transition.zoom': { path: 'vampire_effects::transition::ZoomTransition', abi: 2 },
  'com.vampire.vfx.transition.glitch': { path: 'vampire_effects::transition::GlitchTransition', abi: 2 },
  'com.vampire.vfx.transition.radial_wipe': { path: 'vampire_effects::transition::RadialWipeTransition', abi: 2 },
  'com.vampire.vfx.transition.dissolve': { path: 'vampire_effects::transition::DissolveTransition', abi: 2 },
  'com.vampire.vfx.transition.blur': { path: 'vampire_effects::transition::BlurTransition', abi: 2 },
  'com.vampire.vfx.transition.distortion': { path: 'vampire_effects::transition::DistortionTransition', abi: 2 },
};

fs.mkdirSync(WASM_ROOT, { recursive: true });
const members = [];

for (const m of manifests) {
  const entry = STRUCT_MAP[m.id];
  if (!entry) {
    console.error('Missing STRUCT_MAP entry for', m.id);
    process.exit(1);
  }
  const slug = m.id.replace('com.vampire.vfx.', '').replaceAll('.', '_');
  const pkgName = `vampire_${slug}`;
  const crateDir = path.join(WASM_ROOT, pkgName);
  fs.mkdirSync(path.join(crateDir, 'src'), { recursive: true });
  members.push(`"${pkgName}"`);

  fs.writeFileSync(
    path.join(crateDir, 'Cargo.toml'),
    `[package]
name = "${pkgName}"
version = "1.0.0"
edition = "2024"
license = "MIT OR Apache-2.0"
publish = false

[lib]
crate-type = ["cdylib"]

[dependencies]
vampire-effects = { path = "../../../crates/vampire-effects" }
vampire-wasm-abi = { path = "../../../crates/vampire-wasm-abi" }
`
  );

  const macro = entry.abi === 2 ? 'export_effectcraft_abi2!' : 'export_effectcraft_abi1!';
  fs.writeFileSync(
    path.join(crateDir, 'src', 'lib.rs'),
    `vampire_wasm_abi::${macro}(${entry.path});\n`
  );
}

fs.writeFileSync(
  path.join(WASM_ROOT, 'Cargo.toml'),
  `[workspace]
resolver = "2"
members = [
  ${members.join(',\n  ')}
]

[profile.release]
opt-level = "s"
lto = true
panic = "abort"
strip = "symbols"
`
);

console.log(`Generated ${members.length} EffectCraft WASM plugin crates in ${WASM_ROOT}`);
