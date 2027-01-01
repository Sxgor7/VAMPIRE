<div align="center">
  <img src="assets/branding/github-banner.png" alt="VAMPIRE — Modular Cinematic VFX Suite for EffectCraft" width="100%" />

  <br />
  <br />

  <img src="assets/branding/vampire-logo.svg" alt="VAMPIRE Logo" width="380" />

  <h1>VAMPIRE</h1>
  <p><strong>Modular Cinematic Visual Effects Suite for EffectCraft</strong></p>

  <p>
    54 original visual effects · WebGL2 HDR GPU &amp; deterministic WebAssembly CPU parity ·
    10 editable EffectCraft presets · Dockable ScriptUI panel · External Effect Helper
  </p>

  <p>
    <img src="https://img.shields.io/badge/version-v0.1.0--prerelease-e11d48?style=flat-square" alt="Version v0.1.0" />
    <img src="https://img.shields.io/badge/effects-54%20original-7c3aed?style=flat-square" alt="54 Effects" />
    <img src="https://img.shields.io/badge/presets-10%20editable-1f2937?style=flat-square" alt="10 Presets" />
    <img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-10b981?style=flat-square" alt="License" />
    <img src="https://img.shields.io/badge/target-EffectCraft%200.27%2B%20%7C%20WASM-374151?style=flat-square" alt="EffectCraft 0.27+" />
  </p>
</div>

---

## Introduction

**VAMPIRE** is an original, modular visual effects plugin suite and interactive companion studio built for **EffectCraft** (`0.27.0+`). Inspired by the breadth and workflows of modern commercial post-production VFX suites, every shader, filter, noise primitive, preset, and interface component in VAMPIRE is written from scratch in pure **Rust** (`wasm32-unknown-unknown` + native helper) and **WebGL2 GLSL ES 3.00**.

VAMPIRE ships in four integrated forms built from one shared Rust core:

1. **54 Standalone EffectCraft WebAssembly Plug-ins** (`vampire_*.wasm`, ABI 1 & ABI 2, zero host imports).
2. **External Effect Helper** (`effectcraft-helper-vampire.exe`, Helper Protocol v1, exposing `com.vampire.gpu.* [Helper]`).
3. **Dockable EffectCraft ScriptUI Panel** (`integrations/scriptui/VAMPIRE.jsx`) with search, category filters, preset stack application, and playhead keyframing.
4. **VAMPIRE Studio** (`studio/`), a local dark-themed browser workstation featuring a **WebGL2 `RGBA16F` GPU pipeline**, one-click **WASM CPU Parity** fallback, Before/After wipe comparison, keyframe timeline, and `.ecpreset` v4 export.

---

## Screenshots

> All screenshots below are real captures produced by VAMPIRE Studio (Chrome / Adreno X1-85) and EffectCraft (`0.27.0`).

### VAMPIRE Studio — 8-Panel Dark Workstation (`CPU WASM Parity` & Keyframe Timeline)
![VAMPIRE Studio Workstation UI](assets/screenshots/vampire-studio-ui.png)

### EffectCraft Renders
| Cyberpunk Neon + Lens Flare + Vignette (`.ecpreset` v4) | External Helper Glitch (`effectcraft-helper-vampire.exe`) | ScriptUI Panel Preset Glow (`VAMPIRE.jsx`) |
| :---: | :---: | :---: |
| ![EffectCraft Cyberpunk Neon and Lens Flare](assets/screenshots/effectcraft-cyberpunk-neon-flare.png) | ![EffectCraft External Helper Glitch](assets/screenshots/effectcraft-helper-glitch.png) | ![EffectCraft ScriptUI Glow](assets/screenshots/effectcraft-scriptui-glow.png) |

---

## Feature Overview

- **54 Working Original Effects** across 6 categories (no stubs or placeholder UIs).
- **Linear-Light HDR Processing:** Premultiplied RGBA `f32` pipeline with sRGB↔linear conversions, soft-knee perceptual highlight extraction, and alpha channel preservation.
- **Zero-Import Sandboxed WASM:** Every `.wasm` plugin and the browser `vampire_studio_core.wasm` module execute deterministically with zero OS, filesystem, or network imports.
- **Dual GPU / CPU Execution in Studio:** Hardware **WebGL2 `RGBA16F` float ping-pong FBO** shaders (`EXT_color_buffer_float`) paired with one-click switching to the exact compiled Rust WASM core.
- **Full Parameter & Keyframe System:** Sliders, numeric inputs, angles, checkboxes, popups, color pickers, monitor point picking, reset controls, keyframe diamonds, and interpolation modes (`Linear`, `Ease In/Out`, `Smooth Bezier`, `Hold`).
- **10 Editable Flagship Presets:** Exported as native EffectCraft **Format-4 `.ecpreset` Effect Group** files so every parameter remains editable after applying.
- **Clean-Room Originality:** Zero proprietary source code, trademarks, or commercial presets.

---

## Effect Categories (54 Total)

| Category | Count | Effects |
| :--- | :---: | :--- |
| **A. Light & Glow** | 10 | Advanced Glow, Cinematic Bloom, Neon Glow, Light Rays, Light Leaks, Lens Flare, Streaks, Glare, Starburst, Soft Light |
| **B. Blur & Focus** | 9 | Gaussian Blur, Directional Blur, Radial Blur, Zoom Blur, Motion Blur, Defocus, Bokeh, Lens Blur, Selective Focus |
| **C. Distortion** | 9 | Lens Distortion, Wave Distortion, Turbulence, Heat Haze, Ripple, Displacement, Chromatic Aberration, Fisheye, Pixel Distortion |
| **D. Stylization** | 10 | Film Grain, VHS, RGB Split, Glitch, Scanlines, Halftone, Posterization, Edge Detection, Sketch, Cartoon |
| **E. Cinematic** | 8 | Film Damage, Dust and Scratches, Light Flicker, Cinematic Vignette, Film Gate, Exposure, Color Bleed, Atmospheric Haze |
| **F. Transitions** | 8 | Flash Transition, Light Sweep, Zoom Transition, Glitch Transition, Radial Wipe, Dissolve, Blur Transition, Distortion Transition |

### Included Editable Presets (`presets/ecpresets/`)

1. **Cinematic Glow** — Warm highlight bloom with subtle RGB dispersion.
2. **Dreamy Bloom** — Soft pastel bloom paired with gentle halation wrap.
3. **Cyberpunk Neon** — Magenta/cyan neon edge bloom + radial chromatic aberration.
4. **Anamorphic Streak** — Horizontal cyan-blue specular streaks + vignette.
5. **Vintage Film** — Exposure, organic grain, celluloid damage, and gate vignette.
6. **Analog VHS** — Tracking jitter, tape snow, scanlines, and lateral chroma bleed.
7. **Dream Sequence** — Selective focus vignette with soft warm light wrap.
8. **Atmospheric Light** — Volumetric light rays streaming through depth haze.
9. **Music Video Glitch** — Slice tears, macroblock displacement, and RGB split.
10. **Dramatic Flash** — Overbright exposure flash transition with peak bloom.

---

## Supported Platforms & System Requirements

| Component | Status | Notes |
| :--- | :--- | :--- |
| **Windows 10/11 (x64 & ARM64 running x64 GNU/WASM)** | Tested | Verified on Windows 11 with EffectCraft `0.27.0` and Adreno X1-85 (WebGL2 D3D11). |
| **Linux (CI)** | Build & Test Verified | Verified via GitHub Actions (`ubuntu-latest`) for Rust workspace + all 54 WASM builds. |
| **macOS** | Untested | Pure Rust/WASM crates should build cleanly; installer script is PowerShell (Windows). |

### Requirements
- **EffectCraft `0.27.0+`** (for plugin, helper, `.ecpreset`, and ScriptUI integration).
- **Node.js `20+`** (to run VAMPIRE Studio and code generation scripts).
- **Modern Chromium-based browser** with WebGL2 (`EXT_color_buffer_float` recommended) for VAMPIRE Studio.
- **Rust toolchain (`stable`) + `wasm32-unknown-unknown` target** (to build from source).

---

## Installation Instructions

### Option A: Install from Source (Windows / PowerShell)

1. Build the native helper, unified Studio WASM core, and all 54 EffectCraft `.wasm` plugins:

```powershell
cargo build --release -p vampire-helper --target x86_64-pc-windows-gnu
node tools/generate_wasm_crates.mjs
cargo build --release -p vampire-studio-wasm --target wasm32-unknown-unknown
Push-Location plugins/wasm
cargo build --release --target wasm32-unknown-unknown
Pop-Location
```

2. Generate `VAMPIRE.jsx` and the 10 `.ecpreset` v4 files, then install into EffectCraft:

```powershell
node tools/generate_integrations.mjs
.\tools\install_effectcraft.ps1
```

This installs cleanly without overwriting `prefs.json` or existing EffectCraft projects:
- 54 `vampire_*.wasm` files → `%APPDATA%\EffectCraft\Plug-ins\`
- `effectcraft-helper-vampire.exe` → `%APPDATA%\EffectCraft\helpers\`
- `VAMPIRE.jsx` → `%APPDATA%\EffectCraft\Scripts\ScriptUI Panels\`
- 10 `.ecpreset` v4 files → `D:\EFFECTCRAFT PRESETS\VAMPIRE\`

---

## Setup & Usage Guide

### Using VAMPIRE Inside EffectCraft
- **Effects Menu:** Find all 54 effects under `VAMPIRE Light & Glow`, `VAMPIRE Blur & Focus`, `VAMPIRE Distortion`, `VAMPIRE Stylization`, `VAMPIRE Cinematic`, and `VAMPIRE Transitions`.
- **Dockable Panel:** Open `Window ▸ VAMPIRE.jsx` to search/filter effects, apply single effects, apply editable preset stacks, and keyframe parameters at the playhead.
- **Presets:** Apply any `.ecpreset` file from `presets/ecpresets/` (or `D:\EFFECTCRAFT PRESETS\VAMPIRE\`) via `Animation ▸ Apply Animation Preset...` (`anim.applyPreset`).
- **External Helper:** Run `Effect ▸ Scan for Effect Helpers` (or launch with `EFFECTCRAFT_HELPERS=1`) to expose `com.vampire.gpu.* [Helper]` effects running out-of-process.

### Launching VAMPIRE Studio
```powershell
.\tools\Launch_VAMPIRE_Studio.ps1
```
Or manually:
```bash
node studio/server.mjs
```
Then open `http://127.0.0.1:4789/` in your browser.
- Switch between **GPU WebGL2 HDR** and **CPU WASM Parity** in the top bar.
- Drag the **Split Compare** divider across the canvas to compare Original vs Graded output.
- Click any **Effect** or **Preset** on the left to build an editable stack on the right.
- Toggle **keyframe diamonds** on any parameter, scrub the timeline, and choose interpolation (`Linear`, `Ease In / Out`, `Smooth Bezier`, `Hold Step`).
- Click **Export Frame** for a full-frame PNG or **Export .ecpreset** to write a native EffectCraft Format-4 preset.

---

## Configuration Guide

| Environment Variable | Default | Purpose |
| :--- | :--- | :--- |
| `VAMPIRE_PORT` | `4789` | Port for VAMPIRE Studio's local HTTP server. |
| `VAMPIRE_HOST` | `127.0.0.1` | Bind address for VAMPIRE Studio (keep loopback for local safety). |
| `EFFECTCRAFT_CLI` | Auto-detected (`D:\APP DATA\effectcraft-cli.exe` or `PATH`) | Path to `effectcraft-cli` for Studio's status & apply bridge. |
| `EFFECTCRAFT_HELPERS` | Unset | Set to `1` to auto-start `effectcraft-helper-vampire.exe` in headless `effectcraft-cli` runs. |

---

## Architecture Overview

```text
VAMPIRE/
├── .github/workflows/ci.yml       # Automated Rust, WASM (54 plugins), and Node.js CI
├── assets/
│   ├── branding/                  # Original SVG logo, icon, banner, social preview
│   └── screenshots/               # Real verified Studio & EffectCraft captures
├── crates/
│   ├── vampire-core/              # Frame buffers, pooling, color math, blur/glow, noise
│   ├── vampire-params/            # ABI 1/2 manifests & flat parameter readers
│   ├── vampire-anim/              # Transition curves & envelope helpers
│   ├── vampire-presets/           # 10 editable presets & .ecpreset v4 generator
│   ├── vampire-effects/           # All 54 effects (A–F) + QA test suite
│   ├── vampire-wasm-abi/          # Zero-import EffectCraft WASM ABI 1/2 shims
│   ├── vampire-helper/            # EffectCraft Helper Protocol v1 binary
│   └── vampire-studio-wasm/       # Unified 54-effect CPU fallback WASM core
├── docs/                          # Research, architecture, and roadmap documents
├── integrations/scriptui/         # Generated dockable VAMPIRE.jsx panel
├── plugins/wasm/                  # 54 thin EffectCraft cdylib wrapper crates
├── presets/ecpresets/             # 10 native EffectCraft Format-4 .ecpreset files
├── studio/
│   ├── server.mjs                 # Local HTTP API + EffectCraft bridge
│   └── public/                    # Dark VFX UI, WebGL2 GLSL 300 es shaders & engine
└── tools/                         # Codegen, installer, and Studio launcher scripts
```

---

## Development Instructions

```powershell
# Run full workspace QA suite (all 54 effects, 4 resolutions/aspects, alpha, extremes, 10 presets)
cargo test --workspace --release

# Regenerate WASM plugin wrapper crates after adding/renaming effects
node tools/generate_wasm_crates.mjs

# Regenerate VAMPIRE.jsx and all 10 .ecpreset v4 files
node tools/generate_integrations.mjs

# Validate Studio & tool JS syntax
node --check studio/server.mjs
node --check studio/public/app.js
node --check studio/public/gpu_engine.js
node --check studio/public/gpu_shaders.js
```

---

## Roadmap

- [x] Research report, modular architecture, and integration plan (`docs/`).
- [x] Core rendering engine (`vampire-core`) with premultiplied linear HDR pipeline.
- [x] All 54 original effects across Categories A–F.
- [x] 54 standalone EffectCraft `.wasm` plug-ins (ABI 1 & ABI 2).
- [x] Native EffectCraft External Effect Helper (`effectcraft-helper-vampire.exe`).
- [x] Dockable ScriptUI panel (`VAMPIRE.jsx`) and 10 native `.ecpreset` v4 presets.
- [x] VAMPIRE Studio with WebGL2 HDR GPU + WASM CPU parity toggle.
- [ ] Full WebGPU (`WGSL`) compute pipeline backend (auto-selected when hardware adapter is available).
- [ ] Native desktop GUI regression tests across macOS and Linux builds.
- [ ] Additional community/custom preset packs and parameter expression linking UI.

---

## Known Limitations

- **WebGPU Adapter Availability:** On the tested Windows / Qualcomm Adreno X1-85 Chromium environment, `navigator.gpu.requestAdapter()` returned no adapter, so VAMPIRE Studio uses its hardware **WebGL2 `RGBA16F` float pipeline** with `vampire_studio_core.wasm` as the CPU parity fallback.
- **Headless `effectcraft-cli` Discovery:** Standalone `effectcraft-cli` runs without the desktop window do not auto-scan `%APPDATA%\EffectCraft\Plug-ins`; load via `effect.plugins.load` / `effect.helpers.scan` (or `EFFECTCRAFT_HELPERS=1`). The desktop EffectCraft application scans installed directories automatically.
- **Pre-Release (`v0.1.0`):** Published as an initial pre-release while cross-platform (macOS/Linux) packaging and broader desktop GUI verification continue.

---

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md), and our clean-room originality rules before opening a pull request.

## License

Dual-licensed under either the **MIT License** ([LICENSE-MIT](LICENSE-MIT)) or the **Apache License, Version 2.0** ([LICENSE-APACHE](LICENSE-APACHE)), at your option. See [LICENSE](LICENSE).

## Credits & Acknowledgements

- Built for **EffectCraft** (`0.27.0+`) using its documented WebAssembly ABI 1/2, Helper Protocol v1, Format-4 `.ecpreset`, and ScriptUI APIs.
- All effect algorithms, shaders, presets, branding, and UI assets in Project VAMPIRE are original works.
- No Boris FX or Sapphire trademarks, source code, presets, or assets are included.
