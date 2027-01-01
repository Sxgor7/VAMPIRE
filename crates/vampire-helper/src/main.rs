//! EffectCraft External Effect Helper (`effectcraft-helper-vampire.exe`)
//!
//! Speaks EffectCraft Helper Protocol v1 (`--effectcraft-helper`) over stdin/stdout JSON lines
//! prefixed with `@ec-helper ` and maps/reads/writes the shared frame exchange file directly.

use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, Read, Seek, SeekFrom, Write};
use vampire_core::{BufferPool, FrameCtx, FrameSlice};
use vampire_effects::{EffectRenderCtx, all_effects};
use vampire_presets::{builtin_presets, to_effectcraft_preset_json};

#[derive(Debug, Deserialize)]
struct ImageRef {
    offset: u64,
    width: usize,
    height: usize,
    #[allow(dead_code)]
    origin: Option<[f64; 2]>,
    scale: Option<f64>,
}

fn send_reply(v: &Value) -> io::Result<()> {
    let mut out = io::stdout().lock();
    out.write_all(b"@ec-helper ")?;
    serde_json::to_writer(&mut out, v)?;
    out.write_all(b"\n")?;
    out.flush()
}

fn read_frame_ref(
    file: &mut File,
    img: &ImageRef,
    scratch: &mut Vec<u8>,
) -> io::Result<Vec<[f32; 4]>> {
    let px_count = img.width.saturating_mul(img.height);
    let byte_len = px_count.saturating_mul(16);
    if scratch.len() < byte_len {
        scratch.resize(byte_len, 0);
    }
    file.seek(SeekFrom::Start(img.offset))?;
    file.read_exact(&mut scratch[..byte_len])?;

    let mut pixels: Vec<[f32; 4]> = Vec::with_capacity(px_count);
    for chunk in scratch[..byte_len].chunks_exact(16) {
        pixels.push([
            f32::from_ne_bytes(chunk[0..4].try_into().unwrap()),
            f32::from_ne_bytes(chunk[4..8].try_into().unwrap()),
            f32::from_ne_bytes(chunk[8..12].try_into().unwrap()),
            f32::from_ne_bytes(chunk[12..16].try_into().unwrap()),
        ]);
    }
    Ok(pixels)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--list-json") {
        let effects = all_effects();
        let manifests: Vec<Value> = effects
            .iter()
            .filter_map(|e| serde_json::from_str(&e.manifest().to_manifest_json()).ok())
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&manifests).unwrap_or_default()
        );
        return;
    }

    if args.iter().any(|a| a == "--presets-json") {
        let presets = builtin_presets();
        let ecpresets: Vec<Value> = presets.iter().map(to_effectcraft_preset_json).collect();
        let doc = serde_json::json!({
            "presets": presets,
            "ecpresets": ecpresets
        });
        println!("{}", serde_json::to_string_pretty(&doc).unwrap_or_default());
        return;
    }

    if !args.iter().any(|a| a == "--effectcraft-helper") {
        eprintln!(
            "VAMPIRE External Effect Helper v1.0.0 — run with --effectcraft-helper, --list-json, or --presets-json"
        );
        return;
    }

    let effects = all_effects();
    let mut by_id: HashMap<&'static str, usize> = HashMap::new();
    for (i, fx) in effects.iter().enumerate() {
        by_id.insert(fx.manifest().id, i);
    }

    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();
    let mut frames_file: Option<File> = None;
    let mut frames_err: Option<String> = None;
    let mut pool = BufferPool::new();
    let mut scratch: Vec<u8> = Vec::new();

    while let Some(Ok(line)) = lines.next() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let _ = send_reply(
                    &serde_json::json!({"op":"error","message":format!("bad json: {e}")}),
                );
                continue;
            }
        };
        let op = req.get("op").and_then(|v| v.as_str()).unwrap_or("");
        match op {
            "hello" => {
                if let Some(path) = req.get("frames").and_then(|v| v.as_str()) {
                    match OpenOptions::new().read(true).write(true).open(path) {
                        Ok(f) => {
                            frames_file = Some(f);
                            frames_err = None;
                        }
                        Err(e) => {
                            frames_err = Some(format!("open '{path}': {e}"));
                        }
                    }
                } else {
                    frames_err = Some(format!("hello missing 'frames' field in {req}"));
                }
                let _ = send_reply(&serde_json::json!({
                    "op": "hello",
                    "version": 1,
                    "name": "VAMPIRE VFX Suite",
                    "helper_version": "1.0.0",
                    "loads": []
                }));
            }
            "describe" => {
                let list: Vec<Value> = effects
                    .iter()
                    .filter_map(|e| {
                        let m: Value = serde_json::from_str(&e.manifest().to_manifest_json()).ok()?;
                        // Helper registers distinct `com.vampire.gpu.*` IDs so they never conflict with auto-loaded WASM plugins.
                        let mut m_obj = m.as_object()?.clone();
                        let orig_id = m_obj.get("id")?.as_str()?.to_string();
                        m_obj.insert(
                            "id".into(),
                            Value::String(orig_id.replace("com.vampire.vfx.", "com.vampire.gpu.")),
                        );
                        let orig_name = m_obj.get("name")?.as_str()?.to_string();
                        m_obj.insert("name".into(), Value::String(format!("{orig_name} [Helper]")));
                        Some(serde_json::json!({
                            "manifest": Value::Object(m_obj),
                            "padding": true
                        }))
                    })
                    .collect();
                let _ = send_reply(&serde_json::json!({
                    "op": "effects",
                    "effects": list,
                    "errors": []
                }));
            }
            "padding" => {
                let _ = send_reply(&serde_json::json!({
                    "op": "padding",
                    "pixels": 0
                }));
            }
            "render" => {
                let eff_id = req.get("effect").and_then(|v| v.as_str()).unwrap_or("");
                let mapped_id = eff_id.replace("com.vampire.gpu.", "com.vampire.vfx.");
                let fx_idx = by_id.get(mapped_id.as_str()).copied();
                let time = req.get("time").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let flat: Vec<f64> = req
                    .get("flat")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect())
                    .unwrap_or_default();
                let fref: Option<ImageRef> = req
                    .get("frame")
                    .and_then(|v| serde_json::from_value(v.clone()).ok());
                let prev_ref: Option<ImageRef> = req
                    .get("prev")
                    .and_then(|v| serde_json::from_value(v.clone()).ok());
                let next_ref: Option<ImageRef> = req
                    .get("next")
                    .and_then(|v| serde_json::from_value(v.clone()).ok());
                let sec_ref: Option<ImageRef> = req
                    .get("secondary")
                    .and_then(|v| serde_json::from_value(v.clone()).ok());

                match (fx_idx, fref, frames_file.as_mut()) {
                    (Some(idx), Some(img), Some(file)) => {
                        let mut pixels = match read_frame_ref(file, &img, &mut scratch) {
                            Ok(p) => p,
                            Err(e) => {
                                let _ = send_reply(
                                    &serde_json::json!({"op":"error","message":e.to_string()}),
                                );
                                continue;
                            }
                        };
                        let prev_px = prev_ref
                            .as_ref()
                            .and_then(|r| read_frame_ref(file, r, &mut scratch).ok());
                        let next_px = next_ref
                            .as_ref()
                            .and_then(|r| read_frame_ref(file, r, &mut scratch).ok());
                        let sec_px = sec_ref
                            .as_ref()
                            .and_then(|r| read_frame_ref(file, r, &mut scratch).ok());

                        let mut fctx =
                            FrameCtx::new(img.width, img.height, time, img.scale.unwrap_or(1.0));
                        fctx.has_prev = prev_px.is_some();
                        fctx.has_next = next_px.is_some();

                        let mut ctx = EffectRenderCtx {
                            frame: fctx,
                            prev: prev_px
                                .as_ref()
                                .zip(prev_ref.as_ref())
                                .map(|(p, r)| FrameSlice::new(r.width, r.height, p)),
                            next: next_px
                                .as_ref()
                                .zip(next_ref.as_ref())
                                .map(|(p, r)| FrameSlice::new(r.width, r.height, p)),
                            secondary: sec_px
                                .as_ref()
                                .zip(sec_ref.as_ref())
                                .map(|(p, r)| FrameSlice::new(r.width, r.height, p)),
                            pool: &mut pool,
                        };
                        if let Err(code) = effects[idx].render(&mut ctx, &flat, &mut pixels) {
                            let _ = send_reply(&serde_json::json!({"op":"error","message":format!("render failed code {code}")}));
                            continue;
                        }
                        let byte_len = pixels.len().saturating_mul(16);
                        if scratch.len() < byte_len {
                            scratch.resize(byte_len, 0);
                        }
                        for (p, chunk) in pixels.iter().zip(scratch[..byte_len].chunks_exact_mut(16)) {
                            chunk[0..4].copy_from_slice(&p[0].to_ne_bytes());
                            chunk[4..8].copy_from_slice(&p[1].to_ne_bytes());
                            chunk[8..12].copy_from_slice(&p[2].to_ne_bytes());
                            chunk[12..16].copy_from_slice(&p[3].to_ne_bytes());
                        }
                        let write_res = file
                            .seek(SeekFrom::Start(img.offset))
                            .and_then(|_| file.write_all(&scratch[..byte_len]))
                            .and_then(|_| file.flush());
                        match write_res {
                            Ok(()) => {
                                let _ = send_reply(&serde_json::json!({"op":"done"}));
                            }
                            Err(e) => {
                                let _ = send_reply(
                                    &serde_json::json!({"op":"error","message":e.to_string()}),
                                );
                            }
                        }
                    }
                    (None, _, _) => {
                        let _ = send_reply(&serde_json::json!({
                            "op":"error",
                            "message":format!("unknown effect '{eff_id}' -> '{mapped_id}'")
                        }));
                    }
                    (_, None, _) => {
                        let _ = send_reply(&serde_json::json!({
                            "op":"error",
                            "message":format!("invalid/missing frame ref in {req}")
                        }));
                    }
                    (_, _, None) => {
                        let detail = frames_err.as_deref().unwrap_or("frames file not initialized");
                        let _ = send_reply(&serde_json::json!({
                            "op":"error",
                            "message":format!("frames file unavailable: {detail}")
                        }));
                    }
                }
            }
            "destroy" => {}
            "ping" => {
                let _ = send_reply(&serde_json::json!({"op":"pong"}));
            }
            "shutdown" => break,
            _ => {}
        }
    }
}
