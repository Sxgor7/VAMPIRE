#!/usr/bin/env node
/**
 * VAMPIRE Studio Local Server + EffectCraft Bridge API
 * Serves the Phase 5/6 VAMPIRE WebGL2/WASM Studio UI and bridges live catalogs,
 * editable .ecpreset v4 exports, and effectcraft-cli inspection/application.
 */
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';

const execFileAsync = promisify(execFile);

const ROOT = path.resolve(import.meta.dirname, '..');
const PUBLIC_DIR = path.join(import.meta.dirname, 'public');
const HELPER_EXE = path.join(ROOT, 'target', 'x86_64-pc-windows-gnu', 'release', 'vampire-helper.exe');
const STUDIO_WASM = path.join(ROOT, 'target', 'wasm32-unknown-unknown', 'release', 'vampire_studio_core.wasm');
const EC_CLI = process.env.EFFECTCRAFT_CLI || (fs.existsSync('D:\\APP DATA\\effectcraft-cli.exe') ? 'D:\\APP DATA\\effectcraft-cli.exe' : 'effectcraft-cli');
const PRESET_USER_FILE = path.join(ROOT, 'presets', 'user_presets.json');
const EC_PRESETS_DIR = 'D:\\EFFECTCRAFT PRESETS\\VAMPIRE';

const PORT = Number(process.env.VAMPIRE_PORT || 4789);
const HOST = process.env.VAMPIRE_HOST || '127.0.0.1';

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.mjs': 'application/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.wasm': 'application/wasm',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
};

let cachedCatalog = null;

async function getCatalog(force = false) {
  if (cachedCatalog && !force) return cachedCatalog;
  if (!fs.existsSync(HELPER_EXE)) {
    throw new Error(`Missing helper binary: ${HELPER_EXE}`);
  }
  const [effRes, preRes] = await Promise.all([
    execFileAsync(HELPER_EXE, ['--list-json'], { maxBuffer: 16 * 1024 * 1024 }),
    execFileAsync(HELPER_EXE, ['--presets-json'], { maxBuffer: 8 * 1024 * 1024 }),
  ]);
  const effects = JSON.parse(effRes.stdout);
  const presetBundle = JSON.parse(preRes.stdout);
  cachedCatalog = {
    effects,
    builtinPresets: presetBundle.presets || [],
    ecpresets: presetBundle.ecpresets || [],
  };
  return cachedCatalog;
}

function readUserPresets() {
  if (!fs.existsSync(PRESET_USER_FILE)) return [];
  try {
    return JSON.parse(fs.readFileSync(PRESET_USER_FILE, 'utf8'));
  } catch {
    return [];
  }
}

function writeUserPresets(list) {
  fs.mkdirSync(path.dirname(PRESET_USER_FILE), { recursive: true });
  fs.writeFileSync(PRESET_USER_FILE, JSON.stringify(list, null, 2));
}

function toEffectCraftPreset(preset, effectsCatalog = []) {
  const effectsById = new Map(effectsCatalog.map((e) => [e.id, e]));
  let uid = 1000;
  const ecEffects = (preset.steps || []).map((s) => {
    const manifest = effectsById.get(s.effect_id);
    const groupUid = uid++;
    const children = (manifest ? manifest.params : []).map((p) => {
      const ov = s.params && s.params[p.id] !== undefined ? s.params[p.id] : p.default;
      const isPoint = p.type === 'point';
      const isEnum = p.type === 'popup';
      const isBool = p.type === 'checkbox';
      let ui;
      let val;
      if (p.type === 'slider') {
        ui = {
          decimals: p.decimals,
          kind: 'Slider',
          max: p.max,
          min: p.min,
          slider_max: p.sliderMax,
          slider_min: p.sliderMin,
        };
        val = { t: 'Scalar', v: Number(ov) };
      } else if (p.type === 'angle') {
        ui = { kind: 'Angle' };
        val = { t: 'Scalar', v: Number(ov) };
      } else if (p.type === 'checkbox') {
        ui = { kind: 'Checkbox' };
        val = { t: 'Bool', v: Boolean(ov) };
      } else if (p.type === 'popup') {
        ui = { kind: 'Popup', options: p.options };
        val = { t: 'Enum', v: Math.round(Number(ov) || 0) };
      } else if (p.type === 'point') {
        ui = { kind: 'Point' };
        const arr = Array.isArray(ov) ? ov : p.default;
        val = { t: 'Vec2', v: [Number(arr[0]) * 1920, Number(arr[1]) * 1080] };
      } else {
        ui = { kind: 'Color' };
        val = { t: 'Color', v: Array.isArray(ov) ? ov.map(Number) : p.default };
      }
      return {
        hold_only: isEnum || isBool,
        match: p.id,
        name: p.name,
        node: 'Prop',
        shown_dims: 0,
        spatial: isPoint,
        static_only: false,
        three_d_only: false,
        two_d_only: false,
        ui,
        uid: uid++,
        value: val,
      };
    });

    return {
      children,
      enabled: s.enabled !== false,
      kind: { effect: s.effect_id, kind: 'Effect' },
      match: s.effect_id,
      name: manifest ? manifest.name : s.display_name,
      uid: groupUid,
    };
  });

  return {
    effectcraftAnimationPreset: 4,
    effects: ecEffects,
    name: preset.name,
    properties: [],
    textAnimators: [],
  };
}

function readJsonBody(req) {
  return new Promise((resolve, reject) => {
    let raw = '';
    req.on('data', (chunk) => {
      raw += chunk;
      if (raw.length > 8 * 1024 * 1024) reject(new Error('Body too large'));
    });
    req.on('end', () => {
      try {
        resolve(raw ? JSON.parse(raw) : {});
      } catch (e) {
        reject(e);
      }
    });
    req.on('error', reject);
  });
}

function sendJson(res, status, data) {
  const body = JSON.stringify(data);
  res.writeHead(status, {
    'Content-Type': 'application/json; charset=utf-8',
    'Cache-Control': 'no-store',
  });
  res.end(body);
}

async function checkEffectCraftStatus() {
  const appData = process.env.APPDATA || '';
  const pluginsDir = path.join(appData, 'EffectCraft', 'Plug-ins');
  const scriptUiPath = path.join(appData, 'EffectCraft', 'Scripts', 'ScriptUI Panels', 'VAMPIRE.jsx');
  const helperPath = path.join(appData, 'EffectCraft', 'helpers', 'effectcraft-helper-vampire.exe');

  let installedWasmCount = 0;
  if (fs.existsSync(pluginsDir)) {
    installedWasmCount = fs.readdirSync(pluginsDir).filter((f) => f.startsWith('vampire_') && f.endsWith('.wasm')).length;
  }

  let cliVersion = null;
  try {
    const { stdout } = await execFileAsync(EC_CLI, ['--version'], { timeout: 5000 });
    cliVersion = stdout.trim();
  } catch {
    cliVersion = null;
  }

  return {
    cliAvailable: !!cliVersion,
    cliVersion,
    installedWasmCount,
    scriptUiInstalled: fs.existsSync(scriptUiPath),
    helperInstalled: fs.existsSync(helperPath),
    studioWasmAvailable: fs.existsSync(STUDIO_WASM),
  };
}

const server = http.createServer(async (req, res) => {
  try {
    const url = new URL(req.url || '/', `http://${req.headers.host || '127.0.0.1'}`);
    const pathname = url.pathname;

    if (pathname === '/api/catalog') {
      const cat = await getCatalog(url.searchParams.get('refresh') === '1');
      return sendJson(res, 200, {
        effects: cat.effects,
        presets: [...cat.builtinPresets, ...readUserPresets()],
      });
    }

    if (pathname === '/api/presets' && req.method === 'GET') {
      const cat = await getCatalog();
      return sendJson(res, 200, {
        builtin: cat.builtinPresets,
        user: readUserPresets(),
      });
    }

    if (pathname === '/api/presets' && req.method === 'POST') {
      const body = await readJsonBody(req);
      if (!body || !body.name || !Array.isArray(body.steps)) {
        return sendJson(res, 400, { error: 'Invalid preset payload' });
      }
      const id = body.id || `vampire.user.${body.name.toLowerCase().replace(/[^a-z0-9]+/g, '_')}`;
      const preset = {
        id,
        name: String(body.name),
        category: String(body.category || 'Custom'),
        tags: Array.isArray(body.tags) ? body.tags : ['custom'],
        description: String(body.description || 'User VAMPIRE effect stack preset.'),
        steps: body.steps,
        isUser: true,
      };
      const existing = readUserPresets().filter((p) => p.id !== preset.id);
      existing.push(preset);
      writeUserPresets(existing);

      const cat = await getCatalog();
      const ecpreset = toEffectCraftPreset(preset, cat.effects);
      let exportedPath = null;
      if (body.exportToEffectCraft) {
        fs.mkdirSync(EC_PRESETS_DIR, { recursive: true });
        const safeName = preset.name.replace(/[^a-zA-Z0-9_-]+/g, '_');
        exportedPath = path.join(EC_PRESETS_DIR, `${safeName}.ecpreset`);
        fs.writeFileSync(exportedPath, JSON.stringify(ecpreset, null, 2));
      }
      return sendJson(res, 200, { ok: true, preset, ecpreset, exportedPath });
    }

    if (pathname === '/api/presets/export-ecpreset' && req.method === 'POST') {
      const body = await readJsonBody(req);
      const cat = await getCatalog();
      const ecpreset = toEffectCraftPreset(body, cat.effects);
      fs.mkdirSync(EC_PRESETS_DIR, { recursive: true });
      const safeName = String(body.name || 'VAMPIRE_Preset').replace(/[^a-zA-Z0-9_-]+/g, '_');
      const outPath = path.join(EC_PRESETS_DIR, `${safeName}.ecpreset`);
      fs.writeFileSync(outPath, JSON.stringify(ecpreset, null, 2));
      return sendJson(res, 200, { ok: true, outPath, ecpreset });
    }

    if (pathname === '/api/effectcraft/status') {
      const status = await checkEffectCraftStatus();
      return sendJson(res, 200, status);
    }

    if (pathname === '/api/effectcraft/apply' && req.method === 'POST') {
      const body = await readJsonBody(req);
      const projectPath = body.projectPath;
      const layerIdx = Number(body.layerIndex || 1);
      const stack = Array.isArray(body.stack) ? body.stack : [];
      if (!projectPath || !fs.existsSync(projectPath)) {
        return sendJson(res, 400, { error: 'Provide an existing .ecproj projectPath' });
      }
      const cmds = [{ command: 'file.open', params: { path: projectPath } }];
      stack.forEach((item, sIdx) => {
        if (item.enabled === false) return;
        cmds.push({
          command: 'effect.apply',
          params: { effect: item.effectId, layers: [layerIdx] },
        });
        const effRef = `effects/#${sIdx + 1}`;
        for (const [pId, pVal] of Object.entries(item.params || {})) {
          cmds.push({
            command: 'prop.set',
            params: { layer: layerIdx, path: `${effRef}/${pId}`, value: pVal },
          });
        }
        const kfMap = item.keyframes || {};
        for (const [pId, keys] of Object.entries(kfMap)) {
          if (keys.length > 0) {
            cmds.push({
              command: 'prop.toggleAnimation',
              params: { layer: layerIdx, path: `${effRef}/${pId}` },
            });
          }
          for (const kf of keys) {
            cmds.push({
              command: 'prop.set',
              params: { layer: layerIdx, path: `${effRef}/${pId}`, time: kf.time, value: kf.value },
            });
          }
        }
      });
      cmds.push({ command: 'file.saveAs', params: { path: projectPath } });

      const tmpCmdFile = path.join(ROOT, 'tests', `.tmp_apply_${Date.now()}.json`);
      fs.mkdirSync(path.dirname(tmpCmdFile), { recursive: true });
      fs.writeFileSync(tmpCmdFile, JSON.stringify(cmds));
      try {
        const { stdout, stderr } = await execFileAsync(
          EC_CLI,
          ['--json', 'run', '--commands', tmpCmdFile],
          { timeout: 30000 }
        );
        return sendJson(res, 200, { ok: true, stdout: stdout.trim(), stderr: stderr.trim() });
      } finally {
        if (fs.existsSync(tmpCmdFile)) fs.unlinkSync(tmpCmdFile);
      }
    }

    if (pathname === '/wasm/vampire_studio_core.wasm') {
      if (!fs.existsSync(STUDIO_WASM)) {
        res.writeHead(404);
        return res.end('vampire_studio_core.wasm not built yet');
      }
      res.writeHead(200, {
        'Content-Type': 'application/wasm',
        'Cache-Control': 'no-store',
      });
      return fs.createReadStream(STUDIO_WASM).pipe(res);
    }

    // Static assets under studio/public/
    let rel = pathname === '/' ? '/index.html' : decodeURIComponent(pathname);
    const full = path.resolve(PUBLIC_DIR, `.${rel}`);
    if (!full.startsWith(PUBLIC_DIR)) {
      res.writeHead(403);
      return res.end('Forbidden');
    }
    if (!fs.existsSync(full) || fs.statSync(full).isDirectory()) {
      res.writeHead(404);
      return res.end('Not Found');
    }
    const ext = path.extname(full).toLowerCase();
    res.writeHead(200, {
      'Content-Type': MIME[ext] || 'application/octet-stream',
      'Cache-Control': 'no-store',
    });
    fs.createReadStream(full).pipe(res);
  } catch (err) {
    sendJson(res, 500, { error: err?.message || String(err) });
  }
});

server.listen(PORT, HOST, () => {
  console.log(`VAMPIRE Studio listening at http://${HOST}:${PORT}`);
});
