# Project VAMPIRE — Phase 1 Technical Research Report
## Public Reference Analysis: Boris FX Sapphire & Professional VFX Suite Architecture

**Date:** 2027-01-01  
**Research Method:** Lawful public documentation analysis via Reverse Engineer Anything (REA) browser captures (`borisfx.com/products/sapphire/`, `borisfx.com/documentation/sapphire/ae/intro/`, `general-info/`, `summary-index/`, `glow/`, `lensflare/`, `blur/`, `filmdamage/`, `dissolve/`) and public vendor feature documentation.  
**Clean-Room Rule:** All VAMPIRE algorithms, shaders, UI layouts, presets, and parameter schemas are 100% original implementations derived from standard optical/DSP/color-science principles and public workflow specifications. No proprietary code, binary assets, or commercial presets are extracted or reused.

---

## 1. Major Effect Categories Observed

Industry-standard VFX suites like Boris FX Sapphire (`270+` effects in Sapphire v2027) organize filters into clear artist-centric functional families rather than low-level math primitives:

| Reference Category | Representative Capabilities | VAMPIRE Suite Mapping |
|---|---|---|
| **Lighting (Glows, Beams, Flares, Glints)** | Luminance-thresholded glows (`S_Glow`, `S_UltraGlow`), directional rays (`S_Rays`, `S_EdgeRays`), spatial streaks (`S_Streaks`), procedural multi-element flares (`S_LensFlare`), organic camera leaks (`S_LightLeak`), diffraction glints/glares (`S_Glint`, `S_Glare`), halation (`S_Halation`) | **Category A: Light and Glow** (10 effects: Advanced Glow, Cinematic Bloom, Neon Glow, Light Rays, Light Leaks, Lens Flare, Streaks, Glare, Starburst, Soft Light) |
| **Blur & Sharpen / Defocus** | Separable Box/Triangle/Gaussian blur (`S_Blur`), directional & radial/zoom motion blurs (`S_BlurDirectional`, `S_BlurMotion`, `S_BlurMoCurves`), polygonal iris Circle-of-Confusion defocus (`S_RackDefocus`, `S_AdvancedDefocus`), soft-focus haze (`S_SoftFocus`) | **Category B: Blur and Focus** (9 effects: Gaussian Blur, Directional Blur, Radial Blur, Zoom Blur, Motion Blur, Defocus, Bokeh, Lens Blur, Selective Focus) |
| **Distort & Warps** | Gradient-driven optical warping (`S_Distort`), spectral/chromatic dispersion (`S_DistortRGB`, `S_WarpChroma`, `S_DefocusPrism`), fluid turbulence & heat waves (`S_WarpBubble`, `S_WarpWaves`, `S_WarpPuddle`), radial fisheye (`S_WarpFishEye`), mosaic/pixel displacement (`S_TileScramble`, `S_Diffuse`) | **Category C: Distortion** (9 effects: Lens Distortion, Wave Distortion, Turbulence, Heat Haze, Ripple, Displacement, Chromatic Aberration, Fisheye, Pixel Distortion) |
| **Stylize, Grain & Digital Damage** | Emulsion grain (`S_Grain`, `S_UltraGrain`), analog tape/CRT (`S_VHSDamage`, `S_ScanLines`), digital compression/block glitches (`S_DigitalDamage`, `S_JpegDamage`), halftoning (`S_HalfTone`, `S_HalfToneColor`), posterization (`S_Posterize`), edge/sketch/toon (`S_EdgeDetect`, `S_Sketch`, `S_Cartoon`) | **Category D: Stylization** (10 effects: Film Grain, VHS, RGB Split, Glitch, Scanlines, Halftone, Posterization, Edge Detection, Sketch, Cartoon) |
| **Film & Cinematic Look** | Physical film damage (`S_FilmDamage`, dust/hair/scratches/stain/weave), temporal flicker (`S_Flicker`), lens vignetting (`S_Vignette`), exposure/bleach/halation (`S_FilmEffect`, `S_BleachBypass`, `S_Halation`), depth/atmospheric fog (`S_ZFogExponential`) | **Category E: Cinematic Effects** (8 effects: Film Damage, Dust and Scratches, Light Flicker, Cinematic Vignette, Film Gate, Exposure, Color Bleed, Atmospheric Haze) |
| **Transitions** | Two-clip / outgoing-to-incoming dissolves & wipes coupled with optical energy (`S_Dissolve`, `S_DissolveGlow`, `S_DissolveBlur`, `S_DissolveDistort`, `S_DissolveDigitalDamage`, `S_WipeCircle`/`S_WipeClock`, `S_SwishPan`/`HyperPush`) | **Category F: Transition Effects** (8 effects: Flash Transition, Light Sweep, Zoom Transition, Glitch Transition, Radial Wipe, Dissolve, Blur Transition, Distortion Transition) |

---

## 2. Parameter Conventions & Artist Controls

Public Sapphire parameter documentation reveals consistent, muscle-memory-friendly design patterns across every plugin:

1. **Luminance & Threshold Extraction (Glows/Flares/Glares):**
   - `Threshold` (`0.0+`, default `0.5`) isolates highlights before blur/convolution.
   - `Threshold Add Color` (`RGB`) biases per-channel cutoff so saturated hues do not clip prematurely.
   - `Width X` / `Width Y` enable anisotropic/anamorphic horizontal streaking (`Width Y -> 0` yields pure horizontal streak).
   - `Width Red` / `Width Green` / `Width Blue` (e.g., `1.0 / 1.2 / 1.4`) create physically believable chromatic glow falloffs.
   - `Show` diagnostic popup (`Result` vs `Threshold` / `Edges` / `Matte`) lets artists inspect extraction masks directly in the viewer.
   - `Combine` / Blend Mode popup (`Screen`, `Add`, `Multiply`, `Lighten`, `Soft Light`, `Normal`) controls compositing onto source/background.
2. **Spatial Anchors & Optical Geometry (Flares/Rays/Focus):**
   - `Hotspot` (`[X, Y]`) and `Pivot` (`[X, Y]`): secondary flare ghosts align symmetrically along the vector through the optical center (`position = mix(pivot, hotspot, t)` where `t > 1` extends past hotspot and `t < 0` reflects across pivot).
   - `Occlusion` / `Matte` controls: optional attenuation, softness, inversion, and color tinting before energy generation so halos are not harshly clipped by downstream masks.
3. **Optical Quality & Subpixel Continuity:**
   - `Subpixel` toggle: fractional kernel radii prevent popping during slow animated radius/width ramps.
   - `Filter` selector (`Gauss`, `Triangle`, `Box`) trades organic smoothness vs crispness/speed.
   - `Iris Shape` (`Points` 3–12, `Roundness/Pointiness`, `Rotation`, `Highlight Gain/Threshold`) controls realistic bokeh disks in Defocus/Lens Blur/Bokeh.
4. **Temporal & Transition Envelope Controls:**
   - `Progress / Dissolve Percent` (`0–100%`) plus `Auto Trans` option for clip-duration automation.
   - `Speed` (`>= 1.0`) and `Slow In` / `Slow Out` curve shaping (S-curve easing on transition intensity vs midpoint peak for `Up/Down` flash/glitch bursts).
   - `Random Seed` + deterministic frame/coordinate hashing so re-renders and multi-threaded tiles stay frame-identical.
5. **Standard Master Parameters:**
   - `Mix / Wet-Dry` (`0–100%`), `Enable/Bypass`, `Reset`, `Affect Alpha` / `Alpha Mode` (`Preserve`, `Add Glow Alpha`, `Opaque`), and `Scale / Resolution Independence` (radii expressed relative to layer width/height or scaled by render resolution factor).

---

## 3. Professional VFX Workflows

1. **Non-Destructive Multi-Input Layering:**
   - Effects preserve the source alpha properly in one of three modes: (a) process alpha alongside RGB (blurs, warps, dissolves), (b) pass original alpha unchanged (stylize, scanlines, edge detect), or (c) augment alpha with additive optical energy (`Affect Alpha` for glows, flares, rays).
   - Optional Matte / Secondary Clip inputs are applied *prior* to spatial scattering (blur/glow) so dark matted regions do not bleed into foreground edges and glow tails extend gracefully over masked borders.
2. **Effect Builder & Chaining (`S_Effect` / `S_Transition` pattern):**
   - Artists combine multiple atomic effects into reusable multi-stage stacks (e.g., `Threshold -> Chromatic Glow -> Anamorphic Streak -> Film Grain -> Vignette`), selectively expose/publish high-level macro controls, and save the composite stack as a single shareable preset.
3. **Iterative Diagnostic Inspection:**
   - Interactive view toggles (`Result`, `Threshold / Matte Only`, `Before/After Split`, `Bypass`) let compositors calibrate cutoffs and edge thresholds in real time before rendering final passes.
4. **Flare Designer & Multi-Element Composition:**
   - Lens flares are composed of modular optical primitives (core starburst, anamorphic streak, diffraction iris rings, chromatic ghosts, polygonal aperture reflections, atmospheric dust shimmer) aligned along the Hotspot–Pivot optical axis.

---

## 4. Animation & Keyframe Systems

- **Host-Native Keyframing & Easing:** Every effect parameter maps to animatable scalar, 2D point, angle, boolean, enum, or RGBA color properties with Linear, Bezier (incoming/outgoing influence % and velocity), and Hold interpolation.
- **Built-in Envelope Modes for Transitions & Pulses:** Ramp Up/Down (`0 -> 1`), Symmetric Peak (`Up/Down` bell curve peaking at transition midpoint `0.5` for flash/glow/glitch hits), and temporal flicker noise (periodic wave + smooth random FBM).
- **Shutter-Synchronized Motion Blur:** Optical motion blur averages sub-frame transforms across a virtual shutter interval (`Shutter Angle` `0°–360°`, default `180°`, `Samples` `4–64`), plus deterministic temporal neighbors (`prev_frame`, `next_frame`) for shutter-accurate frame blending and flicker.

---

## 5. GPU Acceleration & Rendering Architecture Requirements

- **Linear-Light 32-bit Floating Point (`f32` Premultiplied RGBA):**
  - Preserves overbright HDR values (`> 1.0`) across stacked glows, flares, exposure, and additive composites without premature 8-bit clipping.
  - Proper sRGB ↔ Linear transfer curves so optical falloffs, Gaussian convolutions, and additive blooms match physical light behavior.
- **GPU Primary + Deterministic CPU Fallback:**
  - Compute shaders (`wgpu` / WGSL on Vulkan/D3D12/Metal/WebGPU) accelerate multi-pass separable blurs, downsample mip pyramids, 2D FFT/convolve approximations, and per-pixel warps for real-time 60 FPS scrubbing.
  - Bit-exact or sub-quantization-threshold (`< 1e-3` in `f32`) CPU fallback guarantees headless CLI, sandboxed WASM, and render-queue parity without GPU lock-in.
- **Resolution Independence:**
  - Spatial parameters (glow radius, blur width, grain size, lens center, light sweep width) scale automatically with render resolution (`scale` factor and normalized `[0..1]` UV coordinates) so 1/4-res interactive previews match full 4K exports.
- **Buffer & Texture Pooling + Bounds Expansion (Padding):**
  - Reusable ping-pong RGBA32F textures/buffers minimize allocations during multi-effect chains; API-2 padding expands layer bounds before rendering glows/flares so light halos do not hard-clip at layer edges.

---

## 6. Preset Management & Effect Linking

- **Structured Portable Presets (JSON):**
  - Store preset metadata (`id`, `name`, `category`, `tags`, `description`, `author`), ordered list of effect nodes + parameter values, optional animation curves/expressions, and expose every underlying parameter for non-destructive editing after application.
- **Category + Tag Filtering & Live Previews:**
  - Filter presets by look category (`Cinematic`, `Glow`, `Neon`, `Retro/Film`, `Glitch`, `Transition`) and preview on live footage, black backdrop, or synthetic test patterns with Before/After comparison.
- **Effect Chaining & Parameter Linking:**
  - Support ordered Effect Stacks (`EffectStack`) with per-slot enable/bypass, blend mix, reordering, plus parameter linking (macro slider/point driving multiple child effect parameters via expressions or EffectCraft property links).

---

## 7. REA Evidence Citations (Phase 1)

- `ev_a2d9a735621510f32e0eea9b942a7922aff88045aedf7987b8c9d954ff7fa27c` — Boris FX Sapphire Product Overview (`https://borisfx.com/products/sapphire/`)
- `ev_cd70cfc8109678a882adf6824a705b00b07153a52da2c01db457b0bb92b51f3c` — Sapphire Plug-ins for After Effects Intro (`https://borisfx.com/documentation/sapphire/ae/intro/`)
- `ev_5b7a4e8e4cff8f3a5a2507e6d0ae9696a5d243b41e9bb74afd2d92649de270ad` — Sapphire General User Info: OCIO, Preset Browser, Flare Designer, Effect Builder, Mocha, GPU Acceleration, Motion Blur, Matte Inputs, Alpha Processing (`https://borisfx.com/documentation/sapphire/ae/general-info/`)
- `ev_ef3f44cb07840f0662299a1d3cf930d24dc9010691dec6927ac70f342f356ab2` — Sapphire Summary Index (`https://borisfx.com/documentation/sapphire/ae/summary-index/`)
- `ev_6eed1dfd6e57f10e64fc3b34a72b499d6b1938c7ff972a65bcee3d68e48dcea2` — `S_Glow` Parameter Reference (`https://borisfx.com/documentation/sapphire/ae/glow/`)
- `ev_61d52ea01357197b148484e4af831e315c1fa7626e22061f6e8e0ac3517677e1` — `S_LensFlare` Parameter Reference (`https://borisfx.com/documentation/sapphire/ae/lensflare/`)
- `ev_c38a43f5176e0226d2a2328ea03ba419119e35dd43ff164a4a4df190e6a4abb6` — `S_Blur` Parameter Reference (`https://borisfx.com/documentation/sapphire/ae/blur/`)
- `ev_a4d29c600a5a97e353836c355484eb67db4bf782861efc0d1555d51c511c2ec9` — `S_FilmDamage` Parameter Reference (`https://borisfx.com/documentation/sapphire/ae/filmdamage/`)
- `ev_28433287a3b9ec43c81630736527f6fe9100e41302500802a35d71f3f9ef4b03` — `S_Dissolve` Transition Reference (`https://borisfx.com/documentation/sapphire/ae/dissolve/`)
