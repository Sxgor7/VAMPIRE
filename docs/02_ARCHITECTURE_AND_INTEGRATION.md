# Project VAMPIRE — Phase 2 Architecture Proposal & Integration Plan

## 1. Inspected EffectCraft Host Environment

Direct inspection of the installed EffectCraft runtime (`D:\APP DATA\effectcraft.exe`, `D:\APP DATA\effectcraft-cli.exe`, version `0.27.0`), application logs (`%APPDATA%\EffectCraft\Logs\effectcraft.log`), project schemas (`D:\THE LAST CONSTANT\Project files\Ep1.ecproj`, `D:\EFFECTCRAFT PRESETS\Blur text.ecproj`), and official EffectCraft specifications (`storytold/effectcraft/docs/{architecture,plugins,external-helpers,effects,mcp}.md`) established:

| Property | Verified Host Specification |
|---|---|
| **Programming Language & Stack** | Pure Rust (`effectcraft_*` crates, `unsafe_code = "forbid"`), `egui` UI, `boa` JS expression/scripting engine |
| **Rendering Architecture** | 32-bit float (`f32` premultiplied RGBA) linear/color-managed pipeline; `wgpu` GPU compositor (`Vulkan` on `Qualcomm(R) Adreno(TM) X1-85 GPU`) + deterministic Rayon CPU reference renderer |
| **Plugin Integration Interface #1 (Primary Auto-Load)** | **WebAssembly Effect Plug-ins (`.wasm`, WebAssembly ABI v1 & v2)** placed in `%APPDATA%\EffectCraft\Plug-ins\`, executed inside `wasmi` (zero imports, deterministic floats, 1 GiB cap, fuel-bounded, `ABI 2` passes `prev` and `next` neighbouring frames via `ec_render2`) |
| **Plugin Integration Interface #2 (Native Helper Protocol)** | **External Effect Helpers (`effectcraft-helper-<name>.exe`)** over stdin/stdout JSON lines + shared frame-exchange file (`API 2`: bounds `padding`, `layer_input`, `input_at`, `params_at`, `group` hierarchy) |
| **UI & Automation Integration** | **Dockable ScriptUI Panels (`.jsx`)** in `%APPDATA%\EffectCraft\Scripts\ScriptUI Panels\` (`After Effects` DOM + ScriptUIGraphics + `app.settings`), **Animation Presets (`.ecpreset` format 4)**, CLI (`effectcraft-cli`), and MCP server |
| **Available Build Toolchains** | Rust `rustc 1.101.0` / `cargo 1.101.0` (`wasm32-unknown-unknown` + `x86_64-pc-windows-gnu`), Node.js `v26.15.1` (ARM64), Chrome/Edge (`WebGL2` `RGBA32F` hardware-accelerated on Adreno X1-85 via ANGLE D3D11) |
| **Toolchain Constraint Discovered** | Installed `x86_64-pc-windows-gnu` lacks `as.exe`/MSVC for `windows-sys` `dlltool` raw-dylib crates; pure-Rust `wasm32-unknown-unknown`, pure-Rust `std + rayon + serde + image`, Node.js, and WebGL2 `RGBA32F` shaders all build and run natively without external toolchains |

---

## 2. Modular System Architecture (`d:\THE LAST CONSTANT\vampire\`)

VAMPIRE separates concerns into eight cleanly decoupled modules:

1. **Core Rendering Engine (`crates/vampire-core`)**
   - `FrameBuffer`: premultiplied RGBA `f32` pixel storage, alpha preservation (`Preserve`, `AddEnergy`, `Opaque`), zero-copy buffer pool / scratch reuse, resolution-independent normalized UVs + `scale` conversion.
   - `ColorSpace`: accurate sRGB ↔ Linear transfer curves, BT.709 luminance weights, filmic shoulder tone-mapping, HDR overbright (`> 1.0`) preservation, HSL/RGB conversions, and 8 standard VFX blend modes (`Normal`, `Screen`, `Add`, `Multiply`, `Lighten`, `SoftLight`, `Overlay`, `ColorDodge`).
   - `Sampling` & `Filters`: bilinear & Catmull-Rom bicubic texture samplers, border handling (`Clamp`, `Transparent`, `Mirror/Repeat`), separable Gaussian / Triangle / Box convolution kernels, downsampled mip-pyramid generator for O(N) large-radius glows/blooms.
   - `Noise`: deterministic integer-hash, value noise, 2D/3D FBM, curl-like turbulence, and temporal film grain/speck/scratch generators seeded deterministically from `(seed, time, pixel_xy)`.

2. **Individual Effects (`crates/vampire-effects`)**
   - All **54 effects** across Categories A–F implemented as pure-Rust, `wasm32-friendly`, deterministic processors implementing a shared `VampireEffect` trait (`manifest()`, `render(&FrameCtx, &ParamValues, &mut FrameBuffer)`).
   - Shared helper kernels (no duplicated blur, threshold, chromatic dispersion, warp, or vignette code).

3. **Parameter Management (`crates/vampire-params`)**
   - Typed parameter descriptors (`Slider`, `Angle`, `Checkbox`, `Popup`, `Point`, `Color`) with defaults, min/max, slider ranges, decimals, group labels, reset-to-default, and `f64` flat-array serialization matching EffectCraft's exact ABI 1/2 packing order.

4. **Animation & Keyframes (`crates/vampire-anim`)**
   - Timeline evaluator supporting `Linear`, `Bezier` (in/out influence % and speed), `EaseInOut`, and `Hold` keyframe interpolation, plus transition envelopes (`Ramp`, `Slow In / Slow Out`, `Midpoint Peak`).

5. **Preset Management (`crates/vampire-presets`)**
   - Portable JSON preset library covering all **10 required flagship presets** (`Cinematic Glow`, `Dreamy Bloom`, `Cyberpunk Neon`, `Anamorphic Streak`, `Vintage Film`, `Analog VHS`, `Dream Sequence`, `Atmospheric Light`, `Music Video Glitch`, `Dramatic Flash`), exposing every underlying effect & parameter non-destructively, plus `.ecpreset` v4 export for EffectCraft.

6. **GPU Acceleration (`studio/gpu/` + `crates/vampire-core`)**
   - **Hardware GPU Pipeline (WebGL2 `RGBA32F` / `RGBA16F` via `EXT_color_buffer_float`, with WebGPU WGSL adapter auto-detection):** Ping-pong float FBO texture pool, multi-pass separable blurs, glow/bloom pyramids, optical flares, warps, grain, film damage, and transitions at 60+ FPS on Adreno X1-85.
   - **Deterministic CPU Fallback:** Exact parity `vampire_studio_core.wasm` (compiled from `vampire-effects`) + multi-core `rayon` CPU path (`effectcraft-helper-vampire.exe`) selectable live in the UI and tested against GPU outputs.

7. **UI Components (`studio/` & `integrations/scriptui/VAMPIRE.jsx`)**
   - **VAMPIRE Studio (`studio/` served locally by `vampire-studio.mjs`):** Premium dark charcoal (`#101115`) & graphite (`#181A20` / `#20232B`) post-production UI with crimson (`#E11D48`) and violet (`#7C3AED`) accents, housing all 8 workspace panels: Effect Browser, Search & Category Filters, Live GPU/CPU Preview Monitor (Before/After split wipe, zoom, alpha checkerboard, image/comp preview), Parameter Inspector, Preset Browser, Timeline & Keyframe Editor, Effect Stack, and GPU/Render Status HUD.
   - **EffectCraft Dockable Panel (`VAMPIRE.jsx`):** Runs directly inside EffectCraft (`Window ▸ VAMPIRE.jsx`) to browse, filter, apply, stack, preset-load, tweak, and keyframe VAMPIRE effects via EffectCraft's native undoable engine commands.

8. **EffectCraft Integration (`plugins/wasm/` + `crates/vampire-helper/` + `tools/`)**
   - **54 `.wasm` ABI 1/2 Plug-ins (`com.vampire.vfx.*`)**: Auto-generated thin crate wrappers compiled to `wasm32-unknown-unknown` and installed into `%APPDATA%\EffectCraft\Plug-ins\` so every VAMPIRE effect loads automatically in EffectCraft GUI & CLI, saves cleanly in `.ecproj`, supports keyframes/expressions, and exports via Render Queue.
   - **External Effect Helper (`effectcraft-helper-vampire.exe`)**: Multi-threaded Rayon helper implementing EffectCraft Helper Protocol v1 + API 2 (`padding`, `layer_input`, `input_at`) installed to `%APPDATA%\EffectCraft\helpers\` for optional native helper acceleration & bounds-padded/multi-layer workflows.

---

## 3. Project Integration Plan & Safety Guardrails

1. **Preserve Existing EffectCraft State:** Existing `effectcraft.exe`, `prefs.json`, `mcp_config.json`, `D:\EFFECTCRAFT PRESETS\`, and `D:\THE LAST CONSTANT\Project files\Ep1.ecproj` are never overwritten; project tests run against dedicated temporary test projects under `d:\THE LAST CONSTANT\vampire\tests\fixtures\`.
2. **Collision-Free Effect Naming:** Every plugin uses ID `com.vampire.vfx.<category>.<slug>` and display name `VAMPIRE <Name>` under 6 dedicated categories (`VAMPIRE Light & Glow`, `VAMPIRE Blur & Focus`, `VAMPIRE Distortion`, `VAMPIRE Stylization`, `VAMPIRE Cinematic`, `VAMPIRE Transitions`) so none collide with EffectCraft's 308 built-in `ec.*` effects.
3. **Version Control:** Initialize a dedicated Git repository inside `d:\THE LAST CONSTANT\vampire` and commit cleanly at each milestone.
4. **Verification Gate:** Every effect and preset must pass unit tests (alpha preservation, 32-bit float HDR safety, multi-resolution consistency, extreme parameters, zero NaNs), live `effectcraft-cli` load + render + `.ecproj` roundtrip verification, and visual preview verification.
