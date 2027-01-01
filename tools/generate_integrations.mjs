#!/usr/bin/env node
/**
 * Generates EffectCraft ScriptUI Panel (`integrations/scriptui/VAMPIRE.jsx`)
 * and all 10 EffectCraft Format-4 `.ecpreset` files (`presets/ecpresets/*.ecpreset`)
 * directly from the compiled `vampire-helper.exe` Rust catalog.
 */
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';

const ROOT = path.resolve(import.meta.dirname, '..');
const HELPER_EXE = path.join(ROOT, 'target', 'x86_64-pc-windows-gnu', 'release', 'vampire-helper.exe');
const SCRIPTUI_DIR = path.join(ROOT, 'integrations', 'scriptui');
const ECPRESET_DIR = path.join(ROOT, 'presets', 'ecpresets');

if (!fs.existsSync(HELPER_EXE)) {
  console.error('Missing helper binary:', HELPER_EXE);
  process.exit(1);
}

const effects = JSON.parse(execFileSync(HELPER_EXE, ['--list-json'], { encoding: 'utf8' }));
const presetBundle = JSON.parse(execFileSync(HELPER_EXE, ['--presets-json'], { encoding: 'utf8' }));
const presets = presetBundle.presets || [];
const ecpresets = presetBundle.ecpresets || [];

fs.mkdirSync(SCRIPTUI_DIR, { recursive: true });
fs.mkdirSync(ECPRESET_DIR, { recursive: true });

const effectsById = new Map(effects.map((e) => [e.id, e]));

function buildEcPresetV4(preset) {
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

// 1. Write 10 editable .ecpreset v4 files
for (let i = 0; i < presets.length; i++) {
  const p = presets[i];
  const ec = buildEcPresetV4(p);
  const fileName = `${p.name.replace(/[^a-zA-Z0-9_-]+/g, '_')}.ecpreset`;
  fs.writeFileSync(path.join(ECPRESET_DIR, fileName), JSON.stringify(ec, null, 2));
}

// 2. Build clean ES3-compatible EffectCraft ScriptUI Panel (VAMPIRE.jsx)
const es3Effects = effects.map((e) => ({
  id: e.id,
  name: e.name,
  category: e.category,
  description: e.description,
  pointParams: e.params.filter((p) => p.type === 'point').map((p) => p.id),
  popupParams: e.params.filter((p) => p.type === 'popup').map((p) => p.id),
}));

const es3Presets = presets.map((p) => ({
  id: p.id,
  name: p.name,
  category: p.category,
  description: p.description,
  steps: p.steps.map((s) => ({
    effectId: s.effect_id,
    displayName: s.display_name,
    enabled: s.enabled,
    params: Object.entries(s.params).map(([k, v]) => ({ k, v })),
  })),
}));

const jsxContent = `// VAMPIRE VFX Suite — Dockable ScriptUI Panel for EffectCraft (Window > VAMPIRE.jsx)
// Auto-synced from Project VAMPIRE (${effects.length} effects, ${presets.length} editable presets).
// Uses only official EffectCraft / ExtendScript DOM APIs; preserves all existing plugins & projects.

(function vampirePanel(thisObj) {
  var EFFECTS = ${JSON.stringify(es3Effects, null, 2)};
  var PRESETS = ${JSON.stringify(es3Presets, null, 2)};

  var CATEGORIES = [
    "All Categories",
    "VAMPIRE Light & Glow",
    "VAMPIRE Blur & Focus",
    "VAMPIRE Distortion",
    "VAMPIRE Stylization",
    "VAMPIRE Cinematic",
    "VAMPIRE Transitions"
  ];

  function getActiveCompAndLayers() {
    var comp = app.project ? app.project.activeItem : null;
    if (!comp || !(comp instanceof CompItem)) {
      return { error: "Open or select an active Composition first." };
    }
    var layers = comp.selectedLayers;
    if (!layers || layers.length === 0) {
      if (comp.numLayers > 0) {
        layers = [comp.layer(1)];
      } else {
        return { error: "Select a layer in the Composition first." };
      }
    }
    return { comp: comp, layers: layers };
  }

  function applySingleEffect(fxMeta) {
    var target = getActiveCompAndLayers();
    if (target.error) return target.error;

    app.beginUndoGroup("Apply " + fxMeta.name);
    var count = 0;
    try {
      for (var i = 0; i < target.layers.length; i++) {
        var lyr = target.layers[i];
        var fxGroup = lyr.property("Effects");
        if (fxGroup && fxGroup.canAddProperty(fxMeta.id)) {
          fxGroup.addProperty(fxMeta.id);
          count++;
        }
      }
    } finally {
      app.endUndoGroup();
    }
    if (count === 0) return "Layer type cannot accept effects, or plugin not loaded.";
    return "Applied " + fxMeta.name + " to " + count + " layer(s).";
  }

  function findEffectMeta(effectId) {
    for (var i = 0; i < EFFECTS.length; i++) {
      if (EFFECTS[i].id === effectId) return EFFECTS[i];
    }
    return null;
  }

  function arrayContains(arr, item) {
    if (!arr) return false;
    for (var i = 0; i < arr.length; i++) if (arr[i] === item) return true;
    return false;
  }

  function applyPresetStack(preset) {
    var target = getActiveCompAndLayers();
    if (target.error) return target.error;

    app.beginUndoGroup("Apply VAMPIRE Preset: " + preset.name);
    var appliedSteps = 0;
    try {
      for (var li = 0; li < target.layers.length; li++) {
        var lyr = target.layers[li];
        var fxGroup = lyr.property("Effects");
        if (!fxGroup) continue;

        for (var si = 0; si < preset.steps.length; si++) {
          var step = preset.steps[si];
          if (!fxGroup.canAddProperty(step.effectId)) continue;
          var effProp = fxGroup.addProperty(step.effectId);
          if (!effProp) continue;
          effProp.enabled = step.enabled !== false;
          appliedSteps++;

          var meta = findEffectMeta(step.effectId);
          for (var pi = 0; pi < step.params.length; pi++) {
            var entry = step.params[pi];
            var p = effProp.property(entry.k);
            if (!p) continue;
            var val = entry.v;
            // ExtendScript Popup properties are 1-based while VAMPIRE manifests are 0-based.
            if (meta && arrayContains(meta.popupParams, entry.k)) {
              val = Number(val) + 1;
            } else if (meta && arrayContains(meta.pointParams, entry.k) && val instanceof Array && val.length === 2) {
              var w = lyr.width || target.comp.width || 1920;
              var h = lyr.height || target.comp.height || 1080;
              val = [val[0] * w, val[1] * h];
            }
            p.setValue(val);
          }
        }
      }
    } finally {
      app.endUndoGroup();
    }
    return "Applied '" + preset.name + "' (" + appliedSteps + " effect pass(es)) - all parameters remain editable.";
  }

  function keyframeSelectedEffects() {
    var target = getActiveCompAndLayers();
    if (target.error) return target.error;
    var t = target.comp.time;
    var keyed = 0;
    app.beginUndoGroup("Keyframe VAMPIRE Parameters");
    try {
      for (var i = 0; i < target.layers.length; i++) {
        var fxGroup = target.layers[i].property("Effects");
        if (!fxGroup) continue;
        for (var e = 1; e <= fxGroup.numProperties; e++) {
          var eff = fxGroup.property(e);
          if (!eff || String(eff.matchName).indexOf("com.vampire.") !== 0) continue;
          for (var p = 1; p <= eff.numProperties; p++) {
            var prop = eff.property(p);
            if (prop && prop.canVaryOverTime) {
              prop.setValueAtTime(t, prop.valueAtTime(t, false));
              keyed++;
            }
          }
        }
      }
    } finally {
      app.endUndoGroup();
    }
    return keyed > 0
      ? "Keyframed " + keyed + " VAMPIRE properties at " + t.toFixed(2) + "s."
      : "Apply a VAMPIRE effect on the selected layer first.";
  }

  // ---- Build ScriptUI Layout ----
  var ui = thisObj instanceof Panel
    ? thisObj
    : new Window("palette", "VAMPIRE VFX Suite", undefined, { resizeable: true });
  ui.orientation = "column";
  ui.alignChildren = ["fill", "top"];
  ui.spacing = 6;
  ui.margins = 10;

  // Branded Canvas Header
  var banner = ui.add("group");
  banner.preferredSize = [290, 34];
  banner.onDraw = function () {
    var g = this.graphics;
    var w = this.size.width;
    var h = this.size.height;
    var bg = g.newBrush(g.BrushType.SOLID_COLOR, [0.06, 0.065, 0.09, 1.0]);
    var bar = g.newBrush(g.BrushType.SOLID_COLOR, [0.88, 0.11, 0.28, 1.0]);
    var accent = g.newBrush(g.BrushType.SOLID_COLOR, [0.49, 0.23, 0.93, 1.0]);
    var txt = g.newPen(g.PenType.SOLID_COLOR, [0.94, 0.95, 0.98, 1.0], 1);
    var sub = g.newPen(g.PenType.SOLID_COLOR, [0.65, 0.68, 0.78, 1.0], 1);

    g.newPath(); g.rectPath(0, 0, w, h); g.fillPath(bg);
    g.newPath(); g.rectPath(0, h - 2, w * 0.55, 2); g.fillPath(bar);
    g.newPath(); g.rectPath(w * 0.55, h - 2, w * 0.45, 2); g.fillPath(accent);
    g.drawString("VAMPIRE VFX", txt, 10, 4);
    g.drawString("54 Effects - 10 Presets", sub, 10, 18);
  };

  // Category & Search Filters
  var filterGrp = ui.add("group");
  filterGrp.orientation = "row";
  filterGrp.alignChildren = ["fill", "center"];
  var catDrop = filterGrp.add("dropdownlist", undefined, CATEGORIES);
  catDrop.selection = 0;
  var searchBox = ui.add("edittext", undefined, "");
  searchBox.helpTip = "Filter effects by name or keyword";

  // Effects Browser
  ui.add("statictext", undefined, "Effects (Double-click or click Apply):");
  var effList = ui.add("listbox", undefined, []);
  effList.preferredSize = [290, 180];

  var effDesc = ui.add("statictext", undefined, "Select an effect to inspect.", { multiline: true });
  effDesc.preferredSize = [290, 34];

  var effActions = ui.add("group");
  effActions.orientation = "row";
  effActions.alignChildren = ["fill", "center"];
  var btnApplyEff = effActions.add("button", undefined, "Apply Selected Effect");
  var btnKeyAll = effActions.add("button", undefined, "Keyframe @ Playhead");

  // Presets Browser
  ui.add("statictext", undefined, "VAMPIRE Look Presets (Editable Stacks):");
  var preList = ui.add("listbox", undefined, []);
  preList.preferredSize = [290, 130];
  for (var pi = 0; pi < PRESETS.length; pi++) {
    preList.add("item", PRESETS[pi].name + "  [" + PRESETS[pi].steps.length + " fx]");
  }
  if (preList.items.length > 0) preList.selection = 0;

  var btnApplyPre = ui.add("button", undefined, "Apply Preset Stack to Layer");
  var statusLbl = ui.add("statictext", undefined, "Ready — " + EFFECTS.length + " VAMPIRE plugins registered.");

  var visibleEffects = [];

  function refreshEffectList() {
    var cat = catDrop.selection ? catDrop.selection.text : "All Categories";
    var q = String(searchBox.text || "").toLowerCase();
    effList.removeAll();
    visibleEffects = [];
    for (var i = 0; i < EFFECTS.length; i++) {
      var e = EFFECTS[i];
      if (cat !== "All Categories" && e.category !== cat) continue;
      if (q.length > 0) {
        var hay = (e.name + " " + e.category + " " + e.description).toLowerCase();
        if (hay.indexOf(q) < 0) continue;
      }
      visibleEffects.push(e);
      effList.add("item", e.name.replace("VAMPIRE ", "") + "  (" + e.category.replace("VAMPIRE ", "") + ")");
    }
    if (effList.items.length > 0) {
      effList.selection = 0;
      effDesc.text = visibleEffects[0].description;
    } else {
      effDesc.text = "No matching VAMPIRE effects.";
    }
  }

  catDrop.onChange = refreshEffectList;
  searchBox.onChanging = refreshEffectList;

  effList.onChange = function () {
    if (!effList.selection) return;
    var fx = visibleEffects[effList.selection.index];
    if (fx) effDesc.text = fx.description;
  };

  effList.onDoubleClick = function () {
    if (!effList.selection) return;
    var fx = visibleEffects[effList.selection.index];
    if (fx) statusLbl.text = applySingleEffect(fx);
  };

  btnApplyEff.onClick = function () {
    if (!effList.selection) {
      statusLbl.text = "Select an effect first.";
      return;
    }
    var fx = visibleEffects[effList.selection.index];
    if (fx) statusLbl.text = applySingleEffect(fx);
  };

  btnApplyPre.onClick = function () {
    if (!preList.selection) {
      statusLbl.text = "Select a preset first.";
      return;
    }
    var pre = PRESETS[preList.selection.index];
    if (pre) statusLbl.text = applyPresetStack(pre);
  };

  btnKeyAll.onClick = function () {
    statusLbl.text = keyframeSelectedEffects();
  };

  refreshEffectList();
  ui.layout.layout(true);
  if (ui instanceof Window) ui.show();
})(this);
`;

fs.writeFileSync(path.join(SCRIPTUI_DIR, 'VAMPIRE.jsx'), jsxContent);
console.log(`Generated VAMPIRE.jsx (${effects.length} effects, ${presets.length} presets) and ${ecpresets.length} .ecpreset v4 files.`);
