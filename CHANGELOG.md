# Changelog

All notable changes to **Project VAMPIRE** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [v0.1.0] - 2027-01-01 (Initial Pre-Release)

### Added
- **54 Original Visual Effects** implemented in pure Rust (`crates/vampire-effects`) across 6 categories:
  - **Light & Glow (10):** Advanced Glow, Cinematic Bloom, Neon Glow, Light Rays, Light Leaks, Lens Flare, Streaks, Glare, Starburst, Soft Light.
  - **Blur & Focus (9):** Gaussian Blur, Directional Blur, Radial Blur, Zoom Blur, Motion Blur, Defocus, Bokeh, Lens Blur, Selective Focus.
  - **Distortion (9):** Lens Distortion, Wave Distortion, Turbulence, Heat Haze, Ripple, Displacement, Chromatic Aberration, Fisheye, Pixel Distortion.
  - **Stylization (10):** Film Grain, VHS, RGB Split, Glitch, Scanlines, Halftone, Posterization, Edge Detection, Sketch, Cartoon.
  - **Cinematic (8):** Film Damage, Dust and Scratches, Light Flicker, Cinematic Vignette, Film Gate, Exposure, Color Bleed, Atmospheric Haze.
  - **Transitions (8):** Flash Transition, Light Sweep, Zoom Transition, Glitch Transition, Radial Wipe, Dissolve, Blur Transition, Distortion Transition.
- **Core Rendering Workspace:**
  - `vampire-core`: premultiplied RGBA `f32` frame buffers, pool reuse, linear/sRGB color conversion, optical blend modes, separable fast Gaussian blur, glow mip pyramid, Sobel gradient, and deterministic noise.
  - `vampire-params`: EffectCraft ABI 1 & 2 manifest generation and flat parameter decoding.
  - `vampire-anim`: transition curve shaping (`slow_in`, `slow_out`, midpoint envelope).
  - `vampire-presets`: 10 editable flagship presets serialized to native EffectCraft Format-4 `.ecpreset` Effect Group JSON.
  - `vampire-wasm-abi`: zero-import WebAssembly ABI 1/2 shims for all 54 standalone `vampire_*.wasm` plug-ins.
  - `vampire-helper`: EffectCraft Helper Protocol v1 executable (`effectcraft-helper-vampire.exe`) exposing `com.vampire.gpu.* [Helper]` effects, `--list-json`, and `--presets-json`.
  - `vampire-studio-wasm`: unified zero-import browser CPU fallback module (`vampire_studio_core.wasm`).
- **10 Flagship Editable Presets (`.ecpreset` v4):** Cinematic Glow, Dreamy Bloom, Cyberpunk Neon, Anamorphic Streak, Vintage Film, Analog VHS, Dream Sequence, Atmospheric Light, Music Video Glitch, Dramatic Flash.
- **VAMPIRE Studio (`studio/`):** Local Node.js server + dark charcoal/crimson/violet 8-panel browser UI featuring WebGL2 `RGBA16F` float ping-pong shaders for all 54 effects, one-click `CPU WASM Parity` toggle, Before/After wipe, keyframe timeline with 4 interpolation curves, and EffectCraft `.ecpreset` export.
- **EffectCraft Dockable ScriptUI Panel:** `integrations/scriptui/VAMPIRE.jsx` with search, category filter, single-effect apply, 10 editable presets (with 1-based ExtendScript Popup handling), and playhead keyframing.
- **Quality Assurance Suite:** Automated tests in `crates/vampire-effects/tests/all_effects_qa.rs` and `flagships.rs` verifying all 54 effects across multiple resolutions, aspect ratios, `scale=0.5`, transparent alpha, extreme parameter bounds, determinism, and preset stacks.
- **Branding, Documentation & CI:** Original logo/branding assets, verified application screenshots, repository documentation, and GitHub Actions workflow.

### Fixed (during initial validation)
- Corrected `ImageRef.origin` deserialization in `vampire-helper` from `[i32; 2]` to `[f64; 2]` to match EffectCraft Helper Protocol v1 payloads.
- Updated `.ecpreset` v4 exporter to emit full EffectCraft Effect Group property trees (`children`, `kind: "Effect"`, `ui` descriptors) for native `anim.applyPreset` compatibility.
- Fixed 1-based ExtendScript Popup indexing in `VAMPIRE.jsx` so preset blend modes apply correctly (`Screen` instead of `Normal`).
- Replaced non-ASCII middle dot in `VAMPIRE.jsx` ScriptUI banner for clean cross-encoding rendering.

### Known Limitations
- **WebGPU Adapter Availability:** On tested Chromium/Qualcomm Adreno X1-85 hardware, `navigator.gpu.requestAdapter()` returned no adapter; VAMPIRE Studio runs its GPU path on **WebGL2 (`EXT_color_buffer_float` `RGBA16F`)** with `vampire_studio_core.wasm` as the CPU parity fallback.
- **Headless `effectcraft-cli` Plugin Discovery:** Standalone CLI sessions without the desktop EffectCraft window do not auto-scan `%APPDATA%\EffectCraft\Plug-ins`; load via `effect.plugins.load` / `effect.helpers.scan` (or `EFFECTCRAFT_HELPERS=1`).
- **Windows ARM64 Native Build:** Workspace crates build cleanly for `x86_64-pc-windows-gnu` and `wasm32-unknown-unknown`. Native GPU windowing crates requiring MSVC/`dlltool.exe` (`wgpu`/`eframe`) are not used in this pre-release.
- **Pre-Release Status:** Published as `v0.1.0` pre-release; EffectCraft desktop GUI visual regression testing across every individual parameter combination and macOS/Linux binaries are planned for future releases.
