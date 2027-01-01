# Project VAMPIRE — Phase 2 Effect Implementation Roadmap (54 Effects + 10 Presets)

## Milestone 1: Core Engine & 7 Flagship Effects (End-to-End Vertical Slice)
Build `vampire-core`, `vampire-params`, `vampire-anim`, `vampire-presets`, `vampire-wasm-abi`, the `.wasm` packager, and verify 7 flagship effects (at least 1 from each category A–F) both in unit tests and inside EffectCraft (`effectcraft-cli`):

| # | Category | Effect Name | Plugin ID | ABI |
|---|---|---|---|---|
| 1 | A. Light & Glow | VAMPIRE Advanced Glow | `com.vampire.vfx.light.advanced_glow` | ABI 1 |
| 2 | A. Light & Glow | VAMPIRE Lens Flare | `com.vampire.vfx.light.lens_flare` | ABI 1 |
| 3 | B. Blur & Focus | VAMPIRE Gaussian Blur | `com.vampire.vfx.blur.gaussian_blur` | ABI 1 |
| 4 | C. Distortion | VAMPIRE Chromatic Aberration | `com.vampire.vfx.distort.chromatic_aberration` | ABI 1 |
| 5 | D. Stylization | VAMPIRE Glitch | `com.vampire.vfx.stylize.glitch` | ABI 2 |
| 6 | E. Cinematic | VAMPIRE Cinematic Vignette | `com.vampire.vfx.cinematic.vignette` | ABI 1 |
| 7 | F. Transition | VAMPIRE Flash Transition | `com.vampire.vfx.transition.flash` | ABI 2 |

## Milestone 2: Complete Category A (Light & Glow — 8 remaining) & Category B (Blur & Focus — 8 remaining)
- **Category A:** Cinematic Bloom, Neon Glow, Light Rays, Light Leaks, Streaks, Glare, Starburst, Soft Light.
- **Category B:** Directional Blur, Radial Blur, Zoom Blur, Motion Blur (ABI 2 `prev`/`next`), Defocus, Bokeh, Lens Blur, Selective Focus.

## Milestone 3: Complete Category C (Distortion — 8 remaining) & Category D (Stylization — 9 remaining)
- **Category C:** Lens Distortion, Wave Distortion, Turbulence, Heat Haze, Ripple, Displacement, Fisheye, Pixel Distortion.
- **Category D:** Film Grain, VHS (ABI 2), RGB Split, Scanlines, Halftone, Posterization, Edge Detection, Sketch, Cartoon.

## Milestone 4: Complete Category E (Cinematic — 7 remaining) & Category F (Transitions — 7 remaining)
- **Category E:** Film Damage (ABI 2), Dust and Scratches, Light Flicker (ABI 2), Film Gate, Exposure, Color Bleed, Atmospheric Haze.
- **Category F:** Light Sweep, Zoom Transition, Glitch Transition, Radial Wipe, Dissolve, Blur Transition, Distortion Transition (all ABI 2 supporting incoming/previous frame blending & progress envelopes).

## Milestone 5: VAMPIRE Studio UI (WebGL2/WebGPU + WASM CPU), Presets & EffectCraft Integration
- Full 10-preset library (`Cinematic Glow`, `Dreamy Bloom`, `Cyberpunk Neon`, `Anamorphic Streak`, `Vintage Film`, `Analog VHS`, `Dream Sequence`, `Atmospheric Light`, `Music Video Glitch`, `Dramatic Flash`), editable + `.ecpreset` export.
- `VAMPIRE.jsx` ScriptUI panel installed into `%APPDATA%\EffectCraft\Scripts\ScriptUI Panels\`.
- `effectcraft-helper-vampire.exe` compiled and installed into `%APPDATA%\EffectCraft\helpers\`.
- `studio/` VAMPIRE Workstation UI (WebGL2 `RGBA32F` GPU + WASM CPU fallback + live EffectCraft project/CLI bridge).

## Milestone 6: Full QA Matrix & EffectCraft End-to-End Verification
- Automated Rust unit & integration suite across all 54 effects (multiple resolutions, aspect ratios, transparent alpha, extreme sliders, stacked effects, animation curves).
- Live EffectCraft verification (`effectcraft-cli` loading all 54 `.wasm` plugins, applying stacks, keyframing, `.ecproj` save/reopen, Render Queue export, visual PNG inspection).
- Live REA browser verification of VAMPIRE Studio UI across GPU WebGL2 & CPU WASM modes, preset editing, timeline scrubbing, and zero console errors.
