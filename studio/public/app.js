/**
 * VAMPIRE Studio Application Controller
 * Manages Effects Catalog, Presets (built-in & editable), Stack, Parameter Inspector,
 * Timeline Keyframes & Interpolation, Split Wipe, GPU/CPU Toggle, and EffectCraft Export.
 */
import { VampireEngine } from './gpu_engine.js';

const CATEGORY_SHORT = {
  all: 'All',
  'VAMPIRE Light & Glow': 'Light & Glow',
  'VAMPIRE Blur & Focus': 'Blur & Focus',
  'VAMPIRE Distortion': 'Distortion',
  'VAMPIRE Stylization': 'Stylization',
  'VAMPIRE Cinematic': 'Cinematic',
  'VAMPIRE Transitions': 'Transitions',
};

const state = {
  effects: [],
  effectsById: new Map(),
  presets: [],
  activeCategory: 'all',
  searchQuery: '',
  stack: [], // [{ uid, effectId, manifest, enabled, params, keyframes: { [paramId]: [{time, value, interp}] } }]
  selectedUid: null,
  backend: 'gpu',
  plateA: 'neon_street',
  plateB: 'city_bokeh',
  width: 960,
  height: 540,
  time: 0.0,
  duration: 5.0,
  playing: false,
  interpolation: 'ease_in_out',
  splitEnabled: true,
  splitRatio: 0.72,
  alphaGrid: false,
  bypassAll: false,
  pickingPointFor: null, // { uid, paramId }
};

const engine = new VampireEngine();
let uidCounter = 1;
let lastFrameTime = performance.now();
let rafId = null;

const $ = (id) => document.getElementById(id);

function showToast(msg) {
  const el = $('toast');
  el.textContent = msg;
  el.classList.remove('hidden');
  clearTimeout(showToast._timer);
  showToast._timer = setTimeout(() => el.classList.add('hidden'), 2800);
}

function defaultParamsFromManifest(manifest) {
  const obj = {};
  for (const p of manifest.params) {
    obj[p.id] = Array.isArray(p.default) ? [...p.default] : p.default;
  }
  return obj;
}

function evalKeyframes(keys, time) {
  if (!keys || keys.length === 0) return undefined;
  const sorted = [...keys].sort((a, b) => a.time - b.time);
  if (time <= sorted[0].time) return sorted[0].value;
  if (time >= sorted[sorted.length - 1].time) return sorted[sorted.length - 1].value;

  for (let i = 0; i < sorted.length - 1; i++) {
    const a = sorted[i];
    const b = sorted[i + 1];
    if (time >= a.time && time <= b.time) {
      const dt = b.time - a.time;
      let u = dt > 1e-6 ? (time - a.time) / dt : 0;
      const mode = a.interp || state.interpolation;
      if (mode === 'hold') return a.value;
      if (mode === 'ease_in_out') u = u * u * (3 - 2 * u);
      else if (mode === 'bezier') {
        const u2 = u * u;
        u = 3 * u2 * (1 - u) * 0.85 + u2 * u + 3 * u * (1 - u) * (1 - u) * 0.15;
      }
      if (typeof a.value === 'number' && typeof b.value === 'number') {
        return a.value + (b.value - a.value) * u;
      }
      if (Array.isArray(a.value) && Array.isArray(b.value)) {
        return a.value.map((v, k) => v + (b.value[k] - v) * u);
      }
      return u < 0.5 ? a.value : b.value;
    }
  }
  return undefined;
}

function evaluatedStack(time) {
  return state.stack.map((item) => {
    const params = { ...item.params };
    for (const [pId, keys] of Object.entries(item.keyframes)) {
      const v = evalKeyframes(keys, time);
      if (v !== undefined) params[pId] = v;
    }
    return { ...item, params };
  });
}

function addEffectToStack(effectId, overrides = {}, selectIt = true) {
  const manifest = state.effectsById.get(effectId);
  if (!manifest) return null;
  const params = defaultParamsFromManifest(manifest);
  for (const [k, v] of Object.entries(overrides)) {
    if (k in params) params[k] = Array.isArray(v) ? [...v] : v;
  }
  const item = {
    uid: `fx_${uidCounter++}`,
    effectId,
    manifest,
    enabled: true,
    params,
    keyframes: {},
  };
  state.stack.push(item);
  if (selectIt) state.selectedUid = item.uid;
  renderStackUI();
  renderInspectorUI();
  renderTimelineLanes();
  scheduleRender();
  return item;
}

function applyPreset(preset) {
  state.stack = [];
  state.selectedUid = null;
  for (const step of preset.steps || []) {
    const item = addEffectToStack(step.effect_id, step.params || {}, false);
    if (item && step.enabled === false) item.enabled = false;
  }
  if (state.stack.length > 0) state.selectedUid = state.stack[0].uid;
  renderStackUI();
  renderInspectorUI();
  renderTimelineLanes();
  scheduleRender();
  showToast(`Applied "${preset.name}" (${state.stack.length} layer effects editable in stack)`);
}

function renderCategoryTabs() {
  const container = $('category-tabs');
  container.innerHTML = '';
  const counts = { all: state.effects.length };
  for (const e of state.effects) counts[e.category] = (counts[e.category] || 0) + 1;

  for (const [cat, label] of Object.entries(CATEGORY_SHORT)) {
    const btn = document.createElement('button');
    btn.className = `chip ${state.activeCategory === cat ? 'active' : ''}`;
    btn.textContent = `${label} (${counts[cat] || 0})`;
    btn.onclick = () => {
      state.activeCategory = cat;
      renderCategoryTabs();
      renderEffectBrowser();
    };
    container.appendChild(btn);
  }
}

function renderEffectBrowser() {
  const q = state.searchQuery.trim().toLowerCase();
  const list = $('effect-list');
  list.innerHTML = '';

  const filtered = state.effects.filter((e) => {
    if (state.activeCategory !== 'all' && e.category !== state.activeCategory) return false;
    if (!q) return true;
    return (
      e.name.toLowerCase().includes(q) ||
      e.category.toLowerCase().includes(q) ||
      e.description.toLowerCase().includes(q)
    );
  });

  $('browser-count').textContent = String(filtered.length);

  for (const e of filtered) {
    const row = document.createElement('div');
    row.className = 'effect-row';
    row.innerHTML = `
      <div class="effect-meta">
        <div class="effect-name">${e.name.replace(/^VAMPIRE\s+/, '')}</div>
        <div class="effect-desc" title="${e.description}">${e.description}</div>
      </div>
      <button class="btn btn-xs btn-subtle">+ Add</button>
    `;
    row.onclick = () => addEffectToStack(e.id);
    list.appendChild(row);
  }
}

function renderPresetBrowser() {
  const list = $('preset-list');
  list.innerHTML = '';
  for (const p of state.presets) {
    const card = document.createElement('div');
    card.className = 'preset-card';
    card.innerHTML = `
      <div class="preset-top">
        <span class="preset-title">${p.name}</span>
        <span class="preset-cat">${p.category} · ${p.steps.length}</span>
      </div>
      <div class="preset-desc">${p.description}</div>
    `;
    card.onclick = () => applyPreset(p);
    list.appendChild(card);
  }
}

function renderStackUI() {
  const list = $('effect-stack');
  list.innerHTML = '';
  if (state.stack.length === 0) {
    list.innerHTML = '<div class="preset-desc" style="padding:12px;">Click any effect or preset on the left to build a stack.</div>';
    return;
  }

  state.stack.forEach((item, idx) => {
    const row = document.createElement('div');
    row.className = `stack-item ${item.uid === state.selectedUid ? 'selected' : ''}`;
    row.innerHTML = `
      <div class="stack-item-left">
        <input type="checkbox" ${item.enabled ? 'checked' : ''} title="Toggle Effect" />
        <span class="stack-item-title">${item.manifest.name.replace(/^VAMPIRE\s+/, '')}</span>
      </div>
      <div class="stack-btns">
        <button class="icon-btn" data-act="up" title="Move Up">↑</button>
        <button class="icon-btn" data-act="down" title="Move Down">↓</button>
        <button class="icon-btn" data-act="del" title="Remove">×</button>
      </div>
    `;
    const chk = row.querySelector('input');
    chk.onclick = (ev) => {
      ev.stopPropagation();
      item.enabled = chk.checked;
      scheduleRender();
    };
    row.querySelector('[data-act="up"]').onclick = (ev) => {
      ev.stopPropagation();
      if (idx > 0) {
        [state.stack[idx - 1], state.stack[idx]] = [state.stack[idx], state.stack[idx - 1]];
        renderStackUI();
        scheduleRender();
      }
    };
    row.querySelector('[data-act="down"]').onclick = (ev) => {
      ev.stopPropagation();
      if (idx < state.stack.length - 1) {
        [state.stack[idx + 1], state.stack[idx]] = [state.stack[idx], state.stack[idx + 1]];
        renderStackUI();
        scheduleRender();
      }
    };
    row.querySelector('[data-act="del"]').onclick = (ev) => {
      ev.stopPropagation();
      state.stack.splice(idx, 1);
      if (state.selectedUid === item.uid) {
        state.selectedUid = state.stack[0]?.uid || null;
      }
      renderStackUI();
      renderInspectorUI();
      renderTimelineLanes();
      scheduleRender();
    };
    row.onclick = () => {
      state.selectedUid = item.uid;
      renderStackUI();
      renderInspectorUI();
      renderTimelineLanes();
    };
    list.appendChild(row);
  });
}

function rgbFloatToHex(rgb) {
  const toH = (x) => Math.max(0, Math.min(255, Math.round(x * 255))).toString(16).padStart(2, '0');
  return `#${toH(rgb[0])}${toH(rgb[1])}${toH(rgb[2])}`;
}

function hexToRgbFloat(hex, oldA = 1.0) {
  const v = hex.replace('#', '');
  return [
    parseInt(v.slice(0, 2), 16) / 255,
    parseInt(v.slice(2, 4), 16) / 255,
    parseInt(v.slice(4, 6), 16) / 255,
    oldA,
  ];
}

function renderInspectorUI() {
  const body = $('param-inspector');
  const titleEl = $('inspector-title');
  const resetBtn = $('btn-reset-effect');
  body.innerHTML = '';

  const item = state.stack.find((s) => s.uid === state.selectedUid);
  if (!item) {
    titleEl.textContent = 'Parameter Inspector';
    resetBtn.disabled = true;
    body.innerHTML = '<div class="preset-desc" style="padding:12px;">Select an effect in the stack to inspect and keyframe its parameters.</div>';
    return;
  }

  titleEl.textContent = item.manifest.name;
  resetBtn.disabled = false;

  const evalParams = evaluatedStack(state.time).find((s) => s.uid === item.uid)?.params || item.params;

  for (const p of item.manifest.params) {
    const row = document.createElement('div');
    row.className = 'param-row';
    const curVal = evalParams[p.id];
    const keys = item.keyframes[p.id] || [];
    const hasAtCur = keys.some((k) => Math.abs(k.time - state.time) < 0.025);

    const head = document.createElement('div');
    head.className = 'param-head';
    head.innerHTML = `
      <span class="param-label">${p.name}</span>
      <div class="param-tools">
        <button class="icon-btn" title="Reset Parameter" style="width:auto;padding:0 5px;">↺</button>
        <button class="kf-btn ${keys.length ? 'tracked' : ''} ${hasAtCur ? 'at-key' : ''}" title="Toggle Keyframe at ${state.time.toFixed(2)}s"></button>
      </div>
    `;

    head.querySelector('.icon-btn').onclick = () => {
      item.params[p.id] = Array.isArray(p.default) ? [...p.default] : p.default;
      delete item.keyframes[p.id];
      renderInspectorUI();
      renderTimelineLanes();
      scheduleRender();
    };

    head.querySelector('.kf-btn').onclick = () => {
      if (!item.keyframes[p.id]) item.keyframes[p.id] = [];
      const arr = item.keyframes[p.id];
      const existingIdx = arr.findIndex((k) => Math.abs(k.time - state.time) < 0.025);
      if (existingIdx >= 0) {
        arr.splice(existingIdx, 1);
      } else {
        const snapVal = Array.isArray(curVal) ? [...curVal] : curVal;
        arr.push({ time: Number(state.time.toFixed(3)), value: snapVal, interp: state.interpolation });
      }
      renderInspectorUI();
      renderTimelineLanes();
      scheduleRender();
    };

    row.appendChild(head);

    const setParamVal = (newVal) => {
      item.params[p.id] = newVal;
      const arr = item.keyframes[p.id];
      if (arr && arr.length > 0) {
        const idx = arr.findIndex((k) => Math.abs(k.time - state.time) < 0.025);
        const cloned = Array.isArray(newVal) ? [...newVal] : newVal;
        if (idx >= 0) arr[idx].value = cloned;
        else arr.push({ time: Number(state.time.toFixed(3)), value: cloned, interp: state.interpolation });
      }
      scheduleRender();
      renderTimelineLanes();
    };

    const ctrls = document.createElement('div');
    ctrls.className = 'param-controls';

    if (p.type === 'slider' || p.type === 'angle') {
      const min = p.type === 'angle' ? -360 : p.sliderMin;
      const max = p.type === 'angle' ? 360 : p.sliderMax;
      const step = p.decimals === 0 ? 1 : Math.pow(10, -Math.min(p.decimals || 2, 3));
      const range = document.createElement('input');
      range.type = 'range';
      range.min = min;
      range.max = max;
      range.step = step;
      range.value = curVal;

      const num = document.createElement('input');
      num.type = 'number';
      num.className = 'param-num';
      num.step = step;
      num.value = Number(curVal).toFixed(p.decimals ?? 1);

      range.oninput = () => {
        const v = Number(range.value);
        num.value = v.toFixed(p.decimals ?? 1);
        setParamVal(v);
      };
      num.onchange = () => {
        let v = Number(num.value);
        if (!Number.isFinite(v)) v = p.default;
        if (p.min !== undefined) v = Math.max(p.min, Math.min(p.max, v));
        range.value = Math.max(min, Math.min(max, v));
        setParamVal(v);
      };
      ctrls.append(range, num);
    } else if (p.type === 'checkbox') {
      const chk = document.createElement('input');
      chk.type = 'checkbox';
      chk.checked = Boolean(curVal);
      chk.onchange = () => {
        setParamVal(chk.checked);
        if (p.id === 'enabled') renderStackUI();
      };
      ctrls.append(chk);
    } else if (p.type === 'popup') {
      const sel = document.createElement('select');
      sel.style.flex = '1';
      p.options.forEach((opt, i) => {
        const o = document.createElement('option');
        o.value = String(i);
        o.textContent = opt;
        if (Math.round(curVal) === i) o.selected = true;
        sel.appendChild(o);
      });
      sel.onchange = () => setParamVal(Number(sel.value));
      ctrls.append(sel);
    } else if (p.type === 'color') {
      const inp = document.createElement('input');
      inp.type = 'color';
      inp.value = rgbFloatToHex(curVal);
      const readout = document.createElement('span');
      readout.className = 'mono';
      readout.style.fontSize = '10px';
      readout.textContent = curVal.slice(0, 3).map((x) => x.toFixed(2)).join(', ');
      inp.oninput = () => {
        const c = hexToRgbFloat(inp.value, curVal[3] ?? 1.0);
        readout.textContent = c.slice(0, 3).map((x) => x.toFixed(2)).join(', ');
        setParamVal(c);
      };
      ctrls.append(inp, readout);
    } else if (p.type === 'point') {
      const nx = document.createElement('input');
      nx.type = 'number';
      nx.className = 'param-num';
      nx.step = '0.01';
      nx.value = Number(curVal[0]).toFixed(3);
      const ny = document.createElement('input');
      ny.type = 'number';
      ny.className = 'param-num';
      ny.step = '0.01';
      ny.value = Number(curVal[1]).toFixed(3);
      const pickBtn = document.createElement('button');
      pickBtn.className = 'btn btn-xs btn-subtle';
      pickBtn.textContent = 'Pick';
      pickBtn.onclick = () => {
        state.pickingPointFor = { uid: item.uid, paramId: p.id };
        showToast('Click anywhere on the Preview Monitor to place point.');
      };
      nx.onchange = () => setParamVal([Number(nx.value), Number(ny.value)]);
      ny.onchange = () => setParamVal([Number(nx.value), Number(ny.value)]);
      ctrls.append('X:', nx, 'Y:', ny, pickBtn);
    }

    row.appendChild(ctrls);
    body.appendChild(row);
  }
}

function renderTimelineLanes() {
  const container = $('keyframe-lanes');
  container.innerHTML = '';
  const item = state.stack.find((s) => s.uid === state.selectedUid);
  if (!item) return;

  for (const [pId, keys] of Object.entries(item.keyframes)) {
    if (!keys || keys.length === 0) continue;
    const lane = document.createElement('div');
    lane.className = 'kf-lane';
    const label = document.createElement('span');
    label.className = 'mono';
    label.style.color = 'var(--text-secondary)';
    label.textContent = pId;
    const track = document.createElement('div');
    track.className = 'kf-track';

    for (const kf of keys) {
      const d = document.createElement('div');
      d.className = 'kf-diamond';
      d.style.left = `${(kf.time / state.duration) * 100}%`;
      d.title = `${kf.time.toFixed(2)}s`;
      d.onclick = () => {
        setTime(kf.time);
        renderInspectorUI();
      };
      track.appendChild(d);
    }
    lane.append(label, track);
    container.appendChild(lane);
  }
}

function setTime(t) {
  state.time = Math.max(0, Math.min(state.duration, t));
  $('timeline-scrubber').value = state.time;
  const frame = Math.round(state.time * 24);
  $('timecode-readout').textContent = `${state.time.toFixed(2)}s · F${String(frame).padStart(3, '0')}`;
  scheduleRender();
}

let renderQueued = false;
function scheduleRender() {
  if (renderQueued) return;
  renderQueued = true;
  requestAnimationFrame(() => {
    renderQueued = false;
    doRender();
  });
}

function doRender() {
  const canvas = $('preview-canvas');
  const active = evaluatedStack(state.time);
  const res = engine.renderFrame(canvas, {
    backend: state.backend,
    plateA: state.plateA,
    plateB: state.plateB,
    stack: active,
    time: state.time,
    bypassAll: state.bypassAll,
    splitEnabled: state.splitEnabled,
    splitRatio: state.splitRatio,
  });

  $('stat-backend').textContent = res.usedBackend === 'gpu' ? 'WebGL2 HDR GPU' : 'WASM CPU PARITY';
  $('stat-ms').textContent = `${res.renderMs.toFixed(1)} ms`;
  const fps = res.renderMs > 0.1 ? Math.min(120, Math.round(1000 / res.renderMs)) : 120;
  $('mon-fps').textContent = `${fps} fps`;
}

function updateSplitDividerPos() {
  const div = $('split-divider');
  div.classList.toggle('hidden', !state.splitEnabled);
  div.style.left = `${state.splitRatio * 100}%`;
}

async function refreshEffectCraftStatus() {
  try {
    const r = await fetch('/api/effectcraft/status');
    const st = await r.json();
    $('stat-ec').textContent = st.cliAvailable
      ? `EC ${st.cliVersion} · ${st.installedWasmCount}/54 WASM`
      : `WASM: ${st.installedWasmCount}/54`;
  } catch {
    $('stat-ec').textContent = 'Offline';
  }
}

async function boot() {
  await engine.init();
  $('stat-adapter').textContent = engine.telemetry.renderer.replace(/ANGLE \((.*)\)/, '$1').slice(0, 38);

  const catResp = await fetch('/api/catalog');
  const cat = await catResp.json();
  state.effects = cat.effects || [];
  state.presets = cat.presets || [];
  for (const e of state.effects) state.effectsById.set(e.id, e);

  renderCategoryTabs();
  renderEffectBrowser();
  renderPresetBrowser();
  await refreshEffectCraftStatus();

  // Default flagship preset loaded cleanly on startup so Monitor is alive immediately
  const defaultPreset = state.presets.find((p) => p.name === 'Cinematic Glow') || state.presets[0];
  if (defaultPreset) {
    applyPreset(defaultPreset);
  } else {
    scheduleRender();
  }

  // Bind Top Controls
  $('btn-engine-gpu').onclick = () => {
    state.backend = 'gpu';
    $('btn-engine-gpu').classList.add('active');
    $('btn-engine-cpu').classList.remove('active');
    scheduleRender();
  };
  $('btn-engine-cpu').onclick = () => {
    state.backend = 'cpu';
    $('btn-engine-cpu').classList.add('active');
    $('btn-engine-gpu').classList.remove('active');
    scheduleRender();
  };
  $('sel-plate').onchange = (e) => {
    state.plateA = e.target.value;
    scheduleRender();
  };
  $('sel-plate-b').onchange = (e) => {
    state.plateB = e.target.value;
    scheduleRender();
  };
  $('sel-resolution').onchange = (e) => {
    const [w, h] = e.target.value.split('x').map(Number);
    state.width = w;
    state.height = h;
    engine.resizeTargets(w, h);
    $('mon-dim').textContent = `${w}×${h}`;
    scheduleRender();
  };
  $('file-upload').onchange = (e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const img = new Image();
    img.onload = () => {
      engine.customImgDataA = img;
      state.plateA = 'custom';
      const opt = [...$('sel-plate').options].find((o) => o.value === 'custom');
      if (!opt) {
        const o = document.createElement('option');
        o.value = 'custom';
        o.textContent = `Custom: ${file.name.slice(0, 18)}`;
        $('sel-plate').appendChild(o);
      }
      $('sel-plate').value = 'custom';
      scheduleRender();
    };
    img.src = URL.createObjectURL(file);
  };

  $('btn-export-png').onclick = () => {
    const prevSplit = state.splitEnabled;
    state.splitEnabled = false;
    doRender();
    const url = $('preview-canvas').toDataURL('image/png');
    const a = document.createElement('a');
    a.href = url;
    a.download = `VAMPIRE_${Date.now()}.png`;
    a.click();
    state.splitEnabled = prevSplit;
    doRender();
    showToast('Exported full-frame graded PNG.');
  };

  $('effect-search').oninput = (e) => {
    state.searchQuery = e.target.value;
    renderEffectBrowser();
  };

  $('btn-split-toggle').onclick = () => {
    state.splitEnabled = !state.splitEnabled;
    $('btn-split-toggle').classList.toggle('active', state.splitEnabled);
    updateSplitDividerPos();
    scheduleRender();
  };
  $('btn-alpha-grid').onclick = () => {
    state.alphaGrid = !state.alphaGrid;
    $('btn-alpha-grid').classList.toggle('active', state.alphaGrid);
    $('viewport-wrap').classList.toggle('alpha-grid', state.alphaGrid);
  };
  $('btn-bypass-all').onclick = () => {
    state.bypassAll = !state.bypassAll;
    $('btn-bypass-all').classList.toggle('active', state.bypassAll);
    scheduleRender();
  };
  $('sel-zoom').onchange = (e) => {
    const z = e.target.value;
    const c = $('preview-canvas');
    if (z === 'fit') {
      c.style.width = '';
      c.style.height = '';
    } else {
      const f = Number(z);
      c.style.width = `${state.width * f}px`;
      c.style.height = `${state.height * f}px`;
    }
  };

  // Split wipe dragging + Point picking
  let draggingSplit = false;
  $('split-divider').onmousedown = (e) => {
    draggingSplit = true;
    e.preventDefault();
  };
  window.addEventListener('mouseup', () => (draggingSplit = false));
  window.addEventListener('mousemove', (e) => {
    if (!draggingSplit) return;
    const rect = $('canvas-stage').getBoundingClientRect();
    state.splitRatio = Math.max(0.05, Math.min(0.95, (e.clientX - rect.left) / rect.width));
    updateSplitDividerPos();
    scheduleRender();
  });

  $('preview-canvas').onclick = (e) => {
    if (!state.pickingPointFor) return;
    const rect = $('preview-canvas').getBoundingClientRect();
    const nx = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    const ny = Math.max(0, Math.min(1, (e.clientY - rect.top) / rect.height));
    const item = state.stack.find((s) => s.uid === state.pickingPointFor.uid);
    if (item) {
      item.params[state.pickingPointFor.paramId] = [nx, ny];
      renderInspectorUI();
      scheduleRender();
    }
    state.pickingPointFor = null;
  };

  // Timeline Transport
  $('timeline-scrubber').oninput = (e) => {
    setTime(Number(e.target.value));
    renderInspectorUI();
  };
  $('btn-prev-frame').onclick = () => {
    setTime(state.time - 1 / 24);
    renderInspectorUI();
  };
  $('btn-next-frame').onclick = () => {
    setTime(state.time + 1 / 24);
    renderInspectorUI();
  };
  $('sel-interp').onchange = (e) => {
    state.interpolation = e.target.value;
    scheduleRender();
  };
  $('btn-clear-kfs').onclick = () => {
    const item = state.stack.find((s) => s.uid === state.selectedUid);
    if (item) {
      item.keyframes = {};
      renderInspectorUI();
      renderTimelineLanes();
      scheduleRender();
    }
  };
  $('btn-play').onclick = () => {
    state.playing = !state.playing;
    $('btn-play').textContent = state.playing ? '❚❚ Pause' : '▶ Play';
    if (state.playing) {
      lastFrameTime = performance.now();
      const step = (now) => {
        if (!state.playing) return;
        const dt = (now - lastFrameTime) / 1000;
        lastFrameTime = now;
        let nextT = state.time + dt;
        if (nextT > state.duration) nextT = 0;
        setTime(nextT);
        rafId = requestAnimationFrame(step);
      };
      rafId = requestAnimationFrame(step);
    } else if (rafId) {
      cancelAnimationFrame(rafId);
    }
  };

  $('btn-clear-stack').onclick = () => {
    state.stack = [];
    state.selectedUid = null;
    renderStackUI();
    renderInspectorUI();
    renderTimelineLanes();
    scheduleRender();
  };

  $('btn-reset-effect').onclick = () => {
    const item = state.stack.find((s) => s.uid === state.selectedUid);
    if (!item) return;
    item.params = defaultParamsFromManifest(item.manifest);
    item.keyframes = {};
    renderInspectorUI();
    renderTimelineLanes();
    scheduleRender();
  };

  $('btn-save-preset').onclick = async () => {
    if (state.stack.length === 0) return showToast('Add at least one effect to save as a preset.');
    const name = window.prompt('Preset name:', `VAMPIRE Look ${state.presets.length + 1}`);
    if (!name) return;
    const payload = {
      name,
      category: state.stack[0].manifest.category.replace(/^VAMPIRE\s+/, ''),
      exportToEffectCraft: true,
      steps: state.stack.map((s) => ({
        effect_id: s.effectId,
        display_name: s.manifest.name,
        enabled: s.enabled,
        params: s.params,
      })),
    };
    const res = await fetch('/api/presets', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    const out = await res.json();
    if (out.ok) {
      state.presets.push(out.preset);
      renderPresetBrowser();
      showToast(`Saved "${name}" + exported .ecpreset to EffectCraft Presets!`);
    }
  };

  $('btn-ec-export').onclick = async () => {
    if (state.stack.length === 0) return showToast('Effect stack is empty.');
    const name = window.prompt('Export EffectCraft .ecpreset filename:', 'VAMPIRE_Custom_Stack');
    if (!name) return;
    const res = await fetch('/api/presets/export-ecpreset', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        name,
        steps: state.stack.map((s) => ({
          effect_id: s.effectId,
          display_name: s.manifest.name,
          enabled: s.enabled,
          params: s.params,
        })),
      }),
    });
    const out = await res.json();
    if (out.ok) showToast(`Exported: ${out.outPath}`);
  };

  updateSplitDividerPos();
}

boot().catch((err) => {
  console.error('VAMPIRE Studio boot failed:', err);
  showToast(`Boot Error: ${err.message}`);
});
