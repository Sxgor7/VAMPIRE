/**
 * VAMPIRE Studio Hybrid Engine:
 * 1. Primary GPU Pipeline: WebGL2 + EXT_color_buffer_float (RGBA16F/RGBA32F ping-pong FBOs)
 *    with WebGPU adapter detection/telemetry.
 * 2. Exact CPU Fallback: Unified zero-import `vampire_studio_core.wasm` running all 54 Rust
 *    effect kernels bit-for-bit with EffectCraft's plugins.
 */
import {
  FULLSCREEN_VERT,
  EXTRACT_GLOW_FRAG,
  SEP_BLUR_FRAG,
  CAT_LIGHT_FRAG,
  CAT_BLUR_FRAG,
  CAT_DISTORT_FRAG,
  CAT_STYLIZE_FRAG,
  CAT_CINEMATIC_FRAG,
  CAT_TRANSITION_FRAG,
  resolveEffectShaderSpec,
  packShaderUniforms,
} from './gpu_shaders.js';

function compileShader(gl, type, source) {
  const sh = gl.createShader(type);
  gl.shaderSource(sh, source);
  gl.compileShader(sh);
  if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
    const info = gl.getShaderInfoLog(sh);
    gl.deleteShader(sh);
    throw new Error(`GLSL compile error: ${info}`);
  }
  return sh;
}

function linkProgram(gl, fragSrc) {
  const vs = compileShader(gl, gl.VERTEX_SHADER, FULLSCREEN_VERT);
  const fs = compileShader(gl, gl.FRAGMENT_SHADER, fragSrc);
  const prog = gl.createProgram();
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
    const info = gl.getProgramInfoLog(prog);
    gl.deleteProgram(prog);
    throw new Error(`Program link error: ${info}`);
  }
  gl.deleteShader(vs);
  gl.deleteShader(fs);
  return {
    prog,
    uTex: gl.getUniformLocation(prog, 'u_tex'),
    uAux: gl.getUniformLocation(prog, 'u_aux'),
    uPrev: gl.getUniformLocation(prog, 'u_prev'),
    uRes: gl.getUniformLocation(prog, 'u_res'),
    uTime: gl.getUniformLocation(prog, 'u_time'),
    uScale: gl.getUniformLocation(prog, 'u_scale'),
    uMode: gl.getUniformLocation(prog, 'u_mode'),
    uP: gl.getUniformLocation(prog, 'u_p[0]'),
  };
}

export class VampireEngine {
  constructor() {
    this.width = 960;
    this.height = 540;
    this.glCanvas = document.createElement('canvas');
    this.gl = null;
    this.floatExt = null;
    this.programs = {};
    this.vao = null;
    this.fbos = [];
    this.texSrcA = null;
    this.texSrcB = null;
    this.wasm = null;
    this.wasmMem = null;

    this.srcCanvasA = document.createElement('canvas');
    this.srcCanvasB = document.createElement('canvas');
    this.cpuWorkCanvas = document.createElement('canvas');
    this.customImgDataA = null;

    this.telemetry = {
      webgpuSupported: false,
      webgl2Supported: false,
      floatTargets: false,
      renderer: 'Probing...',
      wasmReady: false,
    };
  }

  async init() {
    // 1. Probe WebGPU availability transparently
    if (navigator.gpu) {
      try {
        const adapter = await navigator.gpu.requestAdapter();
        this.telemetry.webgpuSupported = !!adapter;
      } catch {
        this.telemetry.webgpuSupported = false;
      }
    }

    // 2. Initialize WebGL2 HDR float pipeline
    const gl = this.glCanvas.getContext('webgl2', {
      alpha: true,
      premultipliedAlpha: false,
      antialias: false,
      preserveDrawingBuffer: true,
    });
    if (gl) {
      this.gl = gl;
      this.telemetry.webgl2Supported = true;
      this.floatExt = gl.getExtension('EXT_color_buffer_float');
      this.telemetry.floatTargets = !!this.floatExt;
      const dbg = gl.getExtension('WEBGL_debug_renderer_info');
      this.telemetry.renderer = dbg
        ? gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL)
        : gl.getParameter(gl.RENDERER);

      this.vao = gl.createVertexArray();
      this.programs = {
        extractGlow: linkProgram(gl, EXTRACT_GLOW_FRAG),
        sepBlur: linkProgram(gl, SEP_BLUR_FRAG),
        light: linkProgram(gl, CAT_LIGHT_FRAG),
        blur: linkProgram(gl, CAT_BLUR_FRAG),
        distort: linkProgram(gl, CAT_DISTORT_FRAG),
        stylize: linkProgram(gl, CAT_STYLIZE_FRAG),
        cinematic: linkProgram(gl, CAT_CINEMATIC_FRAG),
        transition: linkProgram(gl, CAT_TRANSITION_FRAG),
      };
      this.resizeTargets(this.width, this.height);
    }

    // 3. Load unified CPU WASM fallback core (all 54 exact Rust kernels)
    try {
      const resp = await fetch('/wasm/vampire_studio_core.wasm');
      if (resp.ok) {
        const bytes = await resp.arrayBuffer();
        const { instance } = await WebAssembly.instantiate(bytes, {});
        this.wasm = instance.exports;
        this.wasmMem = this.wasm.memory;
        this.telemetry.wasmReady = true;
      }
    } catch (err) {
      console.warn('WASM studio core unavailable:', err);
    }
  }

  resizeTargets(w, h) {
    this.width = w;
    this.height = h;
    this.glCanvas.width = w;
    this.glCanvas.height = h;
    this.srcCanvasA.width = w;
    this.srcCanvasA.height = h;
    this.srcCanvasB.width = w;
    this.srcCanvasB.height = h;
    this.cpuWorkCanvas.width = w;
    this.cpuWorkCanvas.height = h;

    const gl = this.gl;
    if (!gl) return;

    for (const f of this.fbos) {
      gl.deleteFramebuffer(f.fbo);
      gl.deleteTexture(f.tex);
    }
    if (this.texSrcA) gl.deleteTexture(this.texSrcA);
    if (this.texSrcB) gl.deleteTexture(this.texSrcB);

    const internalFmt = this.floatExt ? gl.RGBA16F : gl.RGBA8;
    const type = this.floatExt ? gl.HALF_FLOAT : gl.UNSIGNED_BYTE;

    const makeTarget = () => {
      const tex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.texImage2D(gl.TEXTURE_2D, 0, internalFmt, w, h, 0, gl.RGBA, type, null);

      const fbo = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
      return { tex, fbo };
    };

    // 0 & 1: main ping-pong, 2 & 3: aux glow/blur ping-pong
    this.fbos = [makeTarget(), makeTarget(), makeTarget(), makeTarget()];
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);

    const makeSrcTex = () => {
      const tex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      return tex;
    };
    this.texSrcA = makeSrcTex();
    this.texSrcB = makeSrcTex();
  }

  /** Draws procedural HDR/cinema test plates or loaded user photo into canvas. */
  paintPlate(canvas, kind, time) {
    const w = canvas.width;
    const h = canvas.height;
    const ctx = canvas.getContext('2d');
    if (canvas === this.srcCanvasA && kind === 'custom' && this.customImgDataA) {
      ctx.clearRect(0, 0, w, h);
      ctx.drawImage(this.customImgDataA, 0, 0, w, h);
      return;
    }

    ctx.clearRect(0, 0, w, h);

    if (kind === 'alpha_target') {
      // Transparent background surrounding glowing neon core & prism geometric emblem
      const g = ctx.createRadialGradient(w * 0.5, h * 0.5, 8, w * 0.5, h * 0.5, Math.min(w, h) * 0.34);
      g.addColorStop(0, '#ffffff');
      g.addColorStop(0.28, '#f43f5e');
      g.addColorStop(0.65, '#7c3aed');
      g.addColorStop(1, 'rgba(124, 58, 237, 0.0)');
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(w * 0.5, h * 0.5, Math.min(w, h) * 0.34, 0, Math.PI * 2);
      ctx.fill();

      ctx.strokeStyle = '#38bdf8';
      ctx.lineWidth = Math.max(3, w * 0.008);
      ctx.strokeRect(w * 0.28, h * 0.24, w * 0.44, h * 0.52);

      ctx.fillStyle = '#fef08a';
      ctx.font = `700 ${Math.round(h * 0.08)}px sans-serif`;
      ctx.textAlign = 'center';
      ctx.fillText('VAMPIRE ALPHA', w * 0.5, h * 0.54);
      return;
    }

    if (kind === 'city_bokeh') {
      const sky = ctx.createLinearGradient(0, 0, 0, h);
      sky.addColorStop(0, '#070a14');
      sky.addColorStop(0.58, '#19142b');
      sky.addColorStop(1, '#261428');
      ctx.fillStyle = sky;
      ctx.fillRect(0, 0, w, h);

      // Skyline silhouette
      ctx.fillStyle = '#090b12';
      for (let i = 0; i < 16; i++) {
        const bw = w * (0.045 + ((i * 37) % 5) * 0.015);
        const bh = h * (0.28 + ((i * 73) % 7) * 0.06);
        const bx = (i / 16) * w;
        ctx.fillRect(bx, h - bh, bw, bh);
      }
      // Crisp specular window/street points for flare, bokeh, glow testing
      const pts = [
        [0.24, 0.36, 12, '#38bdf8'],
        [0.42, 0.44, 18, '#fff7ed'],
        [0.58, 0.38, 10, '#f43f5e'],
        [0.72, 0.52, 15, '#a855f7'],
        [0.82, 0.42, 9, '#fbbf24'],
      ];
      for (const [px, py, r, col] of pts) {
        const drift = Math.sin(time * 1.2 + px * 5) * w * 0.012;
        const rg = ctx.createRadialGradient(w * px + drift, h * py, 1, w * px + drift, h * py, r * 2.2);
        rg.addColorStop(0, '#ffffff');
        rg.addColorStop(0.35, col);
        rg.addColorStop(1, 'rgba(0,0,0,0)');
        ctx.fillStyle = rg;
        ctx.beginPath();
        ctx.arc(w * px + drift, h * py, r * 2.2, 0, Math.PI * 2);
        ctx.fill();
      }
      return;
    }

    if (kind === 'portrait_key') {
      const bg = ctx.createLinearGradient(0, 0, w, h);
      bg.addColorStop(0, '#12151f');
      bg.addColorStop(1, '#241822');
      ctx.fillStyle = bg;
      ctx.fillRect(0, 0, w, h);

      // Soft warm rim & cool studio backdrop + silhouette bust for selective focus & skin/film grading
      const key = ctx.createRadialGradient(w * 0.38, h * 0.36, 10, w * 0.45, h * 0.45, Math.min(w, h) * 0.55);
      key.addColorStop(0, 'rgba(255, 224, 188, 0.92)');
      key.addColorStop(0.45, 'rgba(218, 134, 106, 0.45)');
      key.addColorStop(1, 'rgba(20, 18, 30, 0)');
      ctx.fillStyle = key;
      ctx.fillRect(0, 0, w, h);

      // Geometric silhouette + high-contrast rim edge
      ctx.fillStyle = '#33252a';
      ctx.beginPath();
      ctx.ellipse(w * 0.5, h * 0.42, h * 0.14, h * 0.18, 0, 0, Math.PI * 2);
      ctx.fill();
      ctx.beginPath();
      ctx.ellipse(w * 0.5, h * 0.85, h * 0.28, h * 0.28, 0, Math.PI, Math.PI * 2);
      ctx.fill();

      // Catchlight + Magenta rim light bar
      ctx.fillStyle = '#fff5ea';
      ctx.beginPath();
      ctx.arc(w * 0.46, h * 0.39, h * 0.015, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = '#f43f5e';
      ctx.fillRect(w * 0.78, h * 0.15, w * 0.018, h * 0.7);
      return;
    }

    // Default: Neon Alleyway (HDR dark asphalt + vivid crimson/cyan neon tubes + wet speculars)
    const sky = ctx.createLinearGradient(0, 0, 0, h);
    sky.addColorStop(0, '#090b12');
    sky.addColorStop(0.55, '#131624');
    sky.addColorStop(0.60, '#10121a');
    sky.addColorStop(1, '#07080d');
    ctx.fillStyle = sky;
    ctx.fillRect(0, 0, w, h);

    // Horizon grid perspective lines
    ctx.strokeStyle = 'rgba(56, 189, 248, 0.25)';
    ctx.lineWidth = 1.5;
    for (let i = -8; i <= 8; i++) {
      ctx.beginPath();
      ctx.moveTo(w * 0.5 + i * w * 0.018, h * 0.56);
      ctx.lineTo(w * 0.5 + i * w * 0.12, h);
      ctx.stroke();
    }

    // Neon crimson vertical sign + cyan core ring + bright white keylamp
    const driftX = Math.sin(time * 1.4) * w * 0.03;
    ctx.fillStyle = '#ff2a5f';
    ctx.fillRect(w * 0.18, h * 0.20, w * 0.035, h * 0.42);
    ctx.fillStyle = '#ffe4ea';
    ctx.fillRect(w * 0.19, h * 0.22, w * 0.014, h * 0.38);

    ctx.strokeStyle = '#38bdf8';
    ctx.lineWidth = Math.max(5, h * 0.018);
    ctx.beginPath();
    ctx.arc(w * 0.74, h * 0.34, h * 0.11, 0, Math.PI * 2);
    ctx.stroke();

    const sun = ctx.createRadialGradient(w * 0.5 + driftX, h * 0.36, 2, w * 0.5 + driftX, h * 0.36, h * 0.16);
    sun.addColorStop(0, '#ffffff');
    sun.addColorStop(0.28, '#ffedd5');
    sun.addColorStop(0.6, 'rgba(139, 92, 246, 0.45)');
    sun.addColorStop(1, 'rgba(0, 0, 0, 0)');
    ctx.fillStyle = sun;
    ctx.beginPath();
    ctx.arc(w * 0.5 + driftX, h * 0.36, h * 0.16, 0, Math.PI * 2);
    ctx.fill();

    // Puddle streak reflections
    const puddle = ctx.createLinearGradient(w * 0.18, h * 0.62, w * 0.18, h * 0.95);
    puddle.addColorStop(0, 'rgba(255, 42, 95, 0.55)');
    puddle.addColorStop(1, 'rgba(255, 42, 95, 0.0)');
    ctx.fillStyle = puddle;
    ctx.fillRect(w * 0.185, h * 0.62, w * 0.025, h * 0.32);
  }

  uploadCanvasToTexture(tex, srcCanvas) {
    const gl = this.gl;
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, srcCanvas);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
  }

  drawPass(progInfo, targetFbo, tex0, tex1, texPrev, mode, uniformVecs, time) {
    const gl = this.gl;
    gl.bindFramebuffer(gl.FRAMEBUFFER, targetFbo);
    gl.viewport(0, 0, this.width, this.height);
    gl.useProgram(progInfo.prog);
    gl.bindVertexArray(this.vao);

    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, tex0);
    gl.uniform1i(progInfo.uTex, 0);

    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, tex1 || tex0);
    gl.uniform1i(progInfo.uAux, 1);

    gl.activeTexture(gl.TEXTURE2);
    gl.bindTexture(gl.TEXTURE_2D, texPrev || tex0);
    gl.uniform1i(progInfo.uPrev, 2);

    gl.uniform2f(progInfo.uRes, this.width, this.height);
    gl.uniform1f(progInfo.uTime, time);
    gl.uniform1f(progInfo.uScale, this.width / 960);
    gl.uniform1i(progInfo.uMode, mode);
    gl.uniform4fv(progInfo.uP, uniformVecs);

    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  renderGpu(activeEffects, time) {
    const gl = this.gl;
    if (!gl) throw new Error('WebGL2 not initialized');

    this.uploadCanvasToTexture(this.texSrcA, this.srcCanvasA);
    this.uploadCanvasToTexture(this.texSrcB, this.srcCanvasB);

    let readTex = this.texSrcA;
    let writeIdx = 0;

    for (const step of activeEffects) {
      if (!step.enabled || step.params.enabled === false) continue;

      const spec = resolveEffectShaderSpec(step.effectId);
      const packed = packShaderUniforms(step.effectId, step.params, this.width, this.height);
      const auxVec = new Float32Array(32);

      // Optional Aux pre-pass (HDR glow pyramid OR separable Gaussian blur)
      let auxTex = readTex;
      if (spec.needsGlowAux) {
        auxVec[0] = packed.threshold;
        auxVec[1] = packed.knee;
        auxVec[2] = packed.saturation;
        auxVec[4] = packed.tint[0];
        auxVec[5] = packed.tint[1];
        auxVec[6] = packed.tint[2];
        auxVec[7] = packed.tint[3] ?? 1.0;
        this.drawPass(this.programs.extractGlow, this.fbos[2].fbo, readTex, null, null, 0, auxVec, time);

        // 2x separable H+V blur passes on aux FBOs (2 -> 3 -> 2)
        const r = Math.max(2.0, packed.blurRadius);
        auxVec.fill(0);
        auxVec[0] = 1; auxVec[1] = 0; auxVec[2] = r;
        this.drawPass(this.programs.sepBlur, this.fbos[3].fbo, this.fbos[2].tex, null, null, 0, auxVec, time);
        auxVec[0] = 0; auxVec[1] = 1; auxVec[2] = r;
        this.drawPass(this.programs.sepBlur, this.fbos[2].fbo, this.fbos[3].tex, null, null, 0, auxVec, time);
        auxTex = this.fbos[2].tex;
      } else if (spec.needsBlurAux) {
        const r = Math.max(0.5, packed.blurRadius);
        auxVec.fill(0);
        auxVec[0] = 1; auxVec[1] = 0; auxVec[2] = r;
        this.drawPass(this.programs.sepBlur, this.fbos[3].fbo, readTex, null, null, 0, auxVec, time);
        auxVec[0] = 0; auxVec[1] = 1; auxVec[2] = r;
        this.drawPass(this.programs.sepBlur, this.fbos[2].fbo, this.fbos[3].tex, null, null, 0, auxVec, time);
        auxTex = this.fbos[2].tex;
      }

      const catProg = this.programs[spec.cat];
      if (!catProg) continue;

      const target = this.fbos[writeIdx];
      this.drawPass(catProg, target.fbo, readTex, auxTex, this.texSrcB, spec.mode, packed.uniformVecs, time);
      readTex = target.tex;
      writeIdx = 1 - writeIdx;
    }

    // Blit final texture upright to glCanvas default framebuffer
    const passthrough = new Float32Array(32);
    passthrough[0] = 0; // Gaussian mode with mix 0 outputs base directly!
    passthrough[8] = 0.0;
    this.drawPass(this.programs.blur, null, readTex, readTex, this.texSrcB, 0, passthrough, time);
    gl.finish();
  }

  renderCpuWasm(activeEffects, time) {
    if (!this.wasm) throw new Error('WASM CPU core not loaded');

    const w = this.width;
    const h = this.height;
    const workCtx = this.cpuWorkCanvas.getContext('2d', { willReadFrequently: true });
    workCtx.clearRect(0, 0, w, h);
    workCtx.drawImage(this.srcCanvasA, 0, 0, w, h);

    const enabledSteps = activeEffects.filter((s) => s.enabled && s.params.enabled !== false);
    if (enabledSteps.length === 0) return;

    const imgA = workCtx.getImageData(0, 0, w, h);
    const ctxB = this.srcCanvasB.getContext('2d', { willReadFrequently: true });
    const imgB = ctxB.getImageData(0, 0, w, h);

    const pxBytes = w * h * 4;
    const pA = this.wasm.vs_slot_ptr(0, pxBytes);
    const pB = this.wasm.vs_slot_ptr(1, pxBytes);
    new Uint8Array(this.wasmMem.buffer, pA, pxBytes).set(imgA.data);
    new Uint8Array(this.wasmMem.buffer, pB, pxBytes).set(imgB.data);

    const enc = new TextEncoder();

    for (const step of enabledSteps) {
      const idBytes = enc.encode(step.effectId);
      const pId = this.wasm.vs_slot_ptr(4, idBytes.length);
      new Uint8Array(this.wasmMem.buffer, pId, idBytes.length).set(idBytes);

      const flat = [];
      for (const pDef of step.manifest.params) {
        const val = step.params[pDef.id];
        if (pDef.type === 'point') {
          const pt = Array.isArray(val) ? val : pDef.default;
          flat.push((Number(pt[0]) || 0.5) * w, (Number(pt[1]) || 0.5) * h);
        } else if (pDef.type === 'color') {
          const col = Array.isArray(val) ? val : pDef.default;
          flat.push(Number(col[0]) || 0, Number(col[1]) || 0, Number(col[2]) || 0, Number(col[3] ?? 1));
        } else if (pDef.type === 'checkbox') {
          flat.push((val !== undefined ? val : pDef.default) ? 1.0 : 0.0);
        } else {
          flat.push(val !== undefined ? Number(val) : Number(pDef.default));
        }
      }

      const pParams = this.wasm.vs_slot_ptr(3, flat.length * 8);
      new Float64Array(this.wasmMem.buffer, pParams, flat.length).set(flat);

      const rc = this.wasm.vs_render_u8(idBytes.length, w, h, flat.length, time, w / 960, 1);
      if (rc !== 0) {
        throw new Error(`WASM render failed for ${step.effectId} (code ${rc})`);
      }
    }

    const outPtr = this.wasm.vs_slot_ptr(0, pxBytes);
    imgA.data.set(new Uint8ClampedArray(this.wasmMem.buffer, outPtr, pxBytes));
    workCtx.putImageData(imgA, 0, 0);
  }

  /** Renders active stack into `#preview-canvas` with optional Before/After wipe comparison. */
  renderFrame(previewCanvas, options) {
    const {
      backend,
      plateA,
      plateB,
      stack,
      time,
      bypassAll,
      splitEnabled,
      splitRatio,
    } = options;

    this.paintPlate(this.srcCanvasA, plateA, time);
    this.paintPlate(this.srcCanvasB, plateB, time);

    const t0 = performance.now();
    const active = bypassAll ? [] : stack;
    let usedBackend = backend;

    if (backend === 'gpu' && this.gl && active.length > 0) {
      this.renderGpu(active, time);
    } else if (active.length > 0 && this.wasm) {
      usedBackend = 'cpu';
      this.renderCpuWasm(active, time);
    }

    const dt = performance.now() - t0;

    // Composite final visual onto previewCanvas with Before/After wipe
    const pCtx = previewCanvas.getContext('2d');
    const w = this.width;
    const h = this.height;
    if (previewCanvas.width !== w || previewCanvas.height !== h) {
      previewCanvas.width = w;
      previewCanvas.height = h;
    }

    pCtx.clearRect(0, 0, w, h);

    const fxSource =
      active.length === 0
        ? this.srcCanvasA
        : usedBackend === 'gpu'
          ? this.glCanvas
          : this.cpuWorkCanvas;

    if (splitEnabled) {
      const splitPx = Math.round(w * splitRatio);
      // Left side: VAMPIRE graded
      pCtx.save();
      pCtx.beginPath();
      pCtx.rect(0, 0, splitPx, h);
      pCtx.clip();
      pCtx.drawImage(fxSource, 0, 0, w, h);
      pCtx.restore();

      // Right side: Original ungraded
      pCtx.save();
      pCtx.beginPath();
      pCtx.rect(splitPx, 0, w - splitPx, h);
      pCtx.clip();
      pCtx.drawImage(this.srcCanvasA, 0, 0, w, h);
      pCtx.restore();
    } else {
      pCtx.drawImage(fxSource, 0, 0, w, h);
    }

    return { renderMs: dt, usedBackend };
  }
}
