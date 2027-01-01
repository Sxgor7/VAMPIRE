# Security Policy

## Supported Versions

| Version | Supported |
| ------- | --------- |
| `v0.1.x` (pre-release) | Yes (best effort) |

## Reporting a Vulnerability

Please **do not** report security vulnerabilities through public GitHub issues.

If you discover a vulnerability in Project VAMPIRE (for example, in the WebAssembly ABI, `effectcraft-helper-vampire.exe` IPC parser, `studio/server.mjs` local HTTP bridge, or `.ecpreset` parsing):

1. Open a **Private Security Advisory** on GitHub (`Security → Advisories → Report a vulnerability`), or contact the repository owner privately.
2. Include a clear description, affected file(s), reproduction steps, and potential impact.
3. Allow reasonable time for diagnosis and a fix before public disclosure.

## Security Design Notes

- All 54 EffectCraft `.wasm` plug-ins and `vampire_studio_core.wasm` are compiled with **zero host imports** (no filesystem, network, OS random, or process access).
- `studio/server.mjs` binds to `127.0.0.1` (loopback only) by default and serves static files strictly within `studio/public/` using resolved path prefix checks.
- Never run untrusted external helper binaries or expose `studio/server.mjs` directly to the public internet without authentication.
