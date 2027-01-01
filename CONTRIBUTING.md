# Contributing to Project VAMPIRE

Thank you for your interest in contributing to **Project VAMPIRE**.

## Clean-Room Policy

Project VAMPIRE is strictly original software:
- **Do not** submit proprietary source code, decompiled binaries, copyrighted commercial presets, trademarks, or assets from Boris FX Sapphire or any other commercial VFX suite.
- All shaders, filters, noise generators, presets, and UI designs must be original implementations.

## Development Workflow

1. Fork the repository (or create a branch if you have write access).
2. Create a descriptive branch name: `feat/new-effect`, `fix/helper-protocol`, or `docs/update-guide`.
3. Keep changes focused and modular across the existing crate boundaries:
   - `crates/vampire-core`: reusable color, buffer, filter, and noise primitives.
   - `crates/vampire-params`: parameter definitions and ABI decoding.
   - `crates/vampire-effects`: individual effects across categories A–F.
   - `crates/vampire-presets`: preset stacks and `.ecpreset` v4 serialization.
   - `studio/`: WebGL2/WASM Studio frontend and local bridge server.
   - `tools/`: codegen scripts for WASM plug-in crates and EffectCraft integrations.
4. Run the verification suite before opening a pull request:

```powershell
cargo test --workspace --release
cargo build --release -p vampire-helper
cargo build --release -p vampire-studio-wasm --target wasm32-unknown-unknown
node --check studio/server.mjs
node --check studio/public/app.js
node --check studio/public/gpu_engine.js
node --check studio/public/gpu_shaders.js
```

5. If you add or modify an effect or preset manifest:
   - Regenerate the thin WASM crates (`node tools/generate_wasm_crates.mjs`).
   - Regenerate `integrations/scriptui/VAMPIRE.jsx` and `.ecpreset` files (`node tools/generate_integrations.mjs`).
   - Verify no new `ec.` ID collisions or compiler warnings are introduced.

## Pull Request Guidelines

- Describe **what** changed and **why**.
- Include actual test output and screenshots for visual/UI changes.
- Confirm that your effect preserves premultiplied alpha, handles extreme parameter bounds without `NaN`/`Inf`, and renders deterministically.

## Licensing

By contributing, you agree that your contributions will be dual-licensed under **MIT OR Apache-2.0**, matching the project's [LICENSE](LICENSE).
