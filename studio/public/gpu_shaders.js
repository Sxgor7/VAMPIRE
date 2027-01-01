/**
 * VAMPIRE Studio — WebGL2 GLSL ES 3.00 Real-Time HDR Shader Library
 * Implements dedicated GPU shaders for all 54 VAMPIRE effects across Categories A-F,
 * multi-pass separable Gaussian blur/bloom extraction, and Before/After wipe compositor.
 */

export const FULLSCREEN_VERT = `#version 300 es
precision highp float;
out vec2 v_uv;
void main() {
  vec2 pos = vec2((gl_VertexID == 1) ? 3.0 : -1.0, (gl_VertexID == 2) ? 3.0 : -1.0);
  v_uv = 0.5 * pos + 0.5;
  gl_Position = vec4(pos, 0.0, 1.0);
}
`;

const GLSL_SHARED = `
precision highp float;
in vec2 v_uv;
out vec4 fragColor;

uniform sampler2D u_tex;
uniform sampler2D u_aux;
uniform sampler2D u_prev;
uniform vec2 u_res;
uniform float u_time;
uniform float u_scale;
uniform int u_mode;
uniform vec4 u_p[8];

const float PI = 3.14159265;
const float TAU = 6.28318530;

vec3 srgbToLin(vec3 c) {
  c = max(c, vec3(0.0));
  return pow(c, vec3(2.2));
}

vec3 linToSrgb(vec3 c) {
  return pow(max(c, vec3(0.0)), vec3(1.0 / 2.2));
}

float luma(vec3 c) {
  return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

float hash12(vec2 p, float seed) {
  vec3 p3 = fract(vec3(p.xyx + seed * 0.13) * vec3(0.1031, 0.1030, 0.0973));
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}

float vnoise(vec2 x, float seed) {
  vec2 i = floor(x);
  vec2 f = fract(x);
  vec2 u = f * f * (3.0 - 2.0 * f);
  float a = hash12(i, seed);
  float b = hash12(i + vec2(1.0, 0.0), seed);
  float c = hash12(i + vec2(0.0, 1.0), seed);
  float d = hash12(i + vec2(1.0, 1.0), seed);
  return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

float fbm(vec2 p, float seed) {
  float v = 0.0;
  float a = 0.5;
  for (int i = 0; i < 4; i++) {
    v += a * vnoise(p, seed + float(i) * 19.3);
    p = p * 2.03 + vec2(7.1, 13.7);
    a *= 0.5;
  }
  return v;
}

vec2 mirrorUv(vec2 uv) {
  vec2 m = mod(uv, 2.0);
  if (m.x < 0.0) m.x += 2.0;
  if (m.y < 0.0) m.y += 2.0;
  return vec2(m.x > 1.0 ? 2.0 - m.x : m.x, m.y > 1.0 ? 2.0 - m.y : m.y);
}

vec4 sampleEdge(sampler2D s, vec2 uv, int edgeMode) {
  if (edgeMode == 1) {
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) return vec4(0.0);
    return texture(s, uv);
  } else if (edgeMode == 2) {
    return texture(s, mirrorUv(uv));
  } else if (edgeMode == 3) {
    return texture(s, fract(uv));
  }
  return texture(s, clamp(uv, 0.0, 1.0));
}

vec3 blendRgb(vec3 base, vec3 fx, int mode) {
  if (mode == 0) return fx;
  if (mode == 1) return 1.0 - (1.0 - clamp(base, 0.0, 1.0)) * (1.0 - clamp(fx, 0.0, 1.0));
  if (mode == 2) return base + fx;
  if (mode == 3) return base * clamp(fx, 0.0, 1.0);
  if (mode == 4) return max(base, fx);
  if (mode == 6) return mix(2.0 * base * fx, 1.0 - 2.0 * (1.0 - base) * (1.0 - fx), step(0.5, base));
  if (mode == 7) return min(vec3(1.5), base / max(vec3(0.02), 1.0 - clamp(fx, 0.0, 0.98)));
  return 1.0 - (1.0 - base) * (1.0 - clamp(fx, 0.0, 1.0));
}

vec4 compositeOptical(vec4 basePx, vec3 fxSrgb, int blendMode, float affectAlpha, float mixAmt) {
  vec3 outRgb = blendRgb(basePx.rgb, fxSrgb, blendMode);
  float addLum = luma(max(fxSrgb, vec3(0.0)));
  float newA = clamp(basePx.a + addLum * affectAlpha * (1.0 - basePx.a), 0.0, 1.0);
  vec4 target = vec4(clamp(outRgb, 0.0, 2.0), newA);
  return mix(basePx, target, clamp(mixAmt, 0.0, 1.0));
}
`;

export const EXTRACT_GLOW_FRAG = `#version 300 es
${GLSL_SHARED}
void main() {
  vec4 px = texture(u_tex, v_uv);
  float thresh = u_p[0].x;
  float knee = max(u_p[0].y, 0.02);
  float sat = u_p[0].z;
  vec3 tint = srgbToLin(u_p[1].rgb);

  vec3 lin = srgbToLin(px.rgb);
  float peak = 0.60 * luma(px.rgb) + 0.40 * max(px.r, max(px.g, px.b));
  float soft = clamp((peak - thresh + knee) / (2.0 * knee), 0.0, 1.0);
  soft = soft * soft * (3.0 - 2.0 * soft);
  float contrib = max(peak - thresh, 0.0) + soft * knee * 0.35;
  float w = contrib / max(peak, 0.001);

  float y = luma(lin);
  vec3 satLin = max(vec3(0.0), mix(vec3(y), lin, sat)) * w * tint * px.a;
  fragColor = vec4(satLin, clamp(w * px.a, 0.0, 1.0));
}
`;

export const SEP_BLUR_FRAG = `#version 300 es
${GLSL_SHARED}
void main() {
  vec2 dir = u_p[0].xy; // pixel step vector
  float radius = max(u_p[0].z, 0.5);
  vec4 acc = vec4(0.0);
  float wsum = 0.0;
  for (int i = -10; i <= 10; i++) {
    float fi = float(i) / 10.0;
    float w = exp(-fi * fi * 2.5);
    vec2 off = dir * fi * radius / u_res;
    acc += texture(u_tex, clamp(v_uv + off, 0.0, 1.0)) * w;
    wsum += w;
  }
  fragColor = acc / max(wsum, 0.0001);
}
`;

export const CAT_LIGHT_FRAG = `#version 300 es
${GLSL_SHARED}
void main() {
  vec4 base = texture(u_tex, v_uv);
  vec4 bloom = texture(u_aux, v_uv);
  float mixAmt = u_p[2].x;
  int blendMode = int(u_p[2].y + 0.5);
  float affectA = u_p[2].z;
  vec3 tint = srgbToLin(u_p[1].rgb);

  if (u_mode == 0 || u_mode == 1) {
    // Advanced Glow / Cinematic Bloom
    float intensity = u_p[0].w;
    vec3 glowLin = bloom.rgb * intensity;
    // Slight chromatic dispersion on Advanced Glow (mode 0)
    if (u_mode == 0) {
      vec2 radial = (v_uv - 0.5) * 0.004 * u_p[2].w;
      glowLin.r = texture(u_aux, clamp(v_uv + radial, 0.0, 1.0)).r * intensity;
      glowLin.b = texture(u_aux, clamp(v_uv - radial, 0.0, 1.0)).b * intensity;
    }
    vec3 glowSrgb = linToSrgb(glowLin);
    if (u_mode == 0 && u_p[3].x > 0.5) {
      fragColor = vec4(glowSrgb, clamp(base.a + luma(glowSrgb), 0.0, 1.0));
      return;
    }
    fragColor = compositeOptical(base, glowSrgb, blendMode, affectA, mixAmt);
  } else if (u_mode == 2) {
    // Neon Glow: Sobel edge energy + dual neon core & outer fringe
    vec2 px = 1.0 / u_res;
    float tl = luma(texture(u_tex, clamp(v_uv + vec2(-px.x, -px.y), 0.0, 1.0)).rgb);
    float tr = luma(texture(u_tex, clamp(v_uv + vec2( px.x, -px.y), 0.0, 1.0)).rgb);
    float bl = luma(texture(u_tex, clamp(v_uv + vec2(-px.x,  px.y), 0.0, 1.0)).rgb);
    float br = luma(texture(u_tex, clamp(v_uv + vec2( px.x,  px.y), 0.0, 1.0)).rgb);
    float edge = clamp((abs(tr - bl) + abs(tl - br)) * u_p[2].w * 2.2, 0.0, 1.5);
    vec3 c1 = srgbToLin(u_p[1].rgb);
    vec3 c2 = srgbToLin(u_p[3].rgb);
    float intensity = u_p[0].w;
    vec3 neonLin = (bloom.rgb * mix(c2, c1, clamp(luma(bloom.rgb) * 1.6, 0.0, 1.0)) + edge * c1 * 0.65) * intensity;
    fragColor = compositeOptical(base, linToSrgb(neonLin), blendMode, affectA, mixAmt);
  } else if (u_mode == 3) {
    // Light Rays (radial volumetric shafts from center point)
    vec2 center = u_p[3].xy;
    float lenPct = u_p[2].w;
    float bright = u_p[0].w;
    float decay = u_p[3].z;
    vec2 delta = (v_uv - center) * lenPct / 24.0;
    vec2 uv = v_uv;
    vec3 acc = vec3(0.0);
    float weight = 1.0;
    float thresh = u_p[0].x;
    for (int i = 0; i < 24; i++) {
      vec3 sp = texture(u_tex, clamp(uv, 0.0, 1.0)).rgb;
      float p = max(0.0, (0.6 * luma(sp) + 0.4 * max(sp.r, max(sp.g, sp.b))) - thresh);
      acc += srgbToLin(sp) * p * weight;
      uv -= delta;
      weight *= decay;
    }
    vec3 rays = linToSrgb(acc * tint * (bright * 0.14));
    fragColor = compositeOptical(base, rays, blendMode, affectA, mixAmt);
  } else if (u_mode == 4) {
    // Light Leaks: organic drifting gradient ribbons
    float intensity = u_p[0].w;
    float leakScale = max(u_p[2].w, 0.25);
    float ang = radians(u_p[3].z);
    float t = u_time * u_p[3].w;
    mat2 rot = mat2(cos(ang), -sin(ang), sin(ang), cos(ang));
    vec2 p = rot * (v_uv - 0.5) * leakScale + vec2(t * 0.25, -t * 0.15);
    float n1 = fbm(p * 2.2, u_p[4].x);
    float n2 = fbm(p * 3.8 + 4.1, u_p[4].x + 17.0);
    float mask = smoothstep(0.32, 0.95, n1) * 0.75 + smoothstep(0.45, 0.98, n2) * 0.55;
    vec3 ca = srgbToLin(u_p[1].rgb);
    vec3 cb = srgbToLin(u_p[4].yzw);
    vec3 leak = linToSrgb(mix(ca, cb, n2) * mask * intensity);
    fragColor = compositeOptical(base, leak, blendMode, affectA, mixAmt);
  } else if (u_mode == 5) {
    // Lens Flare: primary flare source + anamorphic streak + hexagonal ghosts
    vec2 src = u_p[3].xy;
    float intensity = u_p[0].w;
    float size = max(u_p[2].w, 0.1);
    float chroma = u_p[3].z;
    vec2 aspect = vec2(u_res.x / max(u_res.y, 1.0), 1.0);
    vec2 d = (v_uv - src) * aspect / size;
    float r = length(d);
    float ang = atan(d.y, d.x) + radians(u_p[3].w);
    float rays = pow(max(0.0, cos(ang * 6.0)), 8.0) * 0.35 + 1.0;
    float core = exp(-r * 6.5) * 2.2 + exp(-r * 2.1) * 0.55 * rays;
    float streak = exp(-abs(d.y) * 32.0) * exp(-abs(d.x) * 1.4) * 1.1;
    // Mirror ghosts across center
    vec2 axis = vec2(0.5) - src;
    float ghosts = 0.0;
    for (int g = 1; g <= 4; g++) {
      vec2 gp = src + axis * (float(g) * 0.55);
      float gd = length((v_uv - gp) * aspect / (size * (0.14 + 0.06 * float(g))));
      ghosts += smoothstep(1.0, 0.25, gd) * 0.28;
    }
    vec3 cR = tint * (core + streak + ghosts * (1.0 + chroma));
    vec3 cG = tint * (core + streak * 0.9 + ghosts);
    vec3 cB = tint * (core + streak * (1.0 + chroma) + ghosts * 1.2);
    vec3 flare = linToSrgb(vec3(cR.r, cG.g, cB.b) * intensity);
    fragColor = compositeOptical(base, flare, blendMode, affectA, mixAmt);
  } else if (u_mode == 6 || u_mode == 7 || u_mode == 8) {
    // Streaks (6), Glare (7), Starburst (8)
    float intensity = u_p[0].w;
    float lenPx = max(u_p[2].w, 1.0);
    float rot = radians(u_p[3].z);
    int blades = (u_mode == 6) ? 1 : int(clamp(u_p[3].w, 2.0, 12.0));
    float thresh = u_p[0].x;
    vec3 spike = vec3(0.0);
    for (int b = 0; b < 12; b++) {
      if (b >= blades) break;
      float a = rot + float(b) * PI / float(max(blades, 1));
      vec2 dir = vec2(cos(a), sin(a)) * (lenPx / u_res);
      for (int s = -6; s <= 6; s++) {
        vec2 suv = clamp(v_uv + dir * (float(s) / 6.0), 0.0, 1.0);
        vec3 px = texture(u_tex, suv).rgb;
        float e = max(0.0, (0.6 * luma(px) + 0.4 * max(px.r, max(px.g, px.b))) - thresh);
        float w = 1.0 - abs(float(s)) / 7.0;
        spike += srgbToLin(px) * e * w;
      }
    }
    vec3 outLin = (spike / float(max(blades, 1) * 4)) * tint * intensity + bloom.rgb * intensity * 0.45;
    fragColor = compositeOptical(base, linToSrgb(outLin), blendMode, affectA, mixAmt);
  } else {
    // Soft Light (9) — warm halation soft-focus wrap
    float strength = u_p[0].w;
    vec3 softSrgb = bloom.rgb * (1.0 + u_p[3].z * vec3(0.25, 0.05, -0.2)) * strength;
    vec3 blended = 1.0 - (1.0 - base.rgb) * (1.0 - clamp(softSrgb, 0.0, 0.85));
    fragColor = mix(base, vec4(clamp(blended, 0.0, 1.0), base.a), mixAmt);
  }
}
`;

export const CAT_BLUR_FRAG = `#version 300 es
${GLSL_SHARED}
void main() {
  vec4 base = texture(u_tex, v_uv);
  float mixAmt = u_p[2].x;
  int edgeMode = int(u_p[2].y + 0.5);
  float radius = max(u_p[0].x, 0.0);

  if (u_mode == 0) {
    // Gaussian Blur uses u_aux pre-blurred separable FBO
    vec4 b = texture(u_aux, v_uv);
    fragColor = mix(base, b, mixAmt);
  } else if (u_mode == 1 || u_mode == 4) {
    // Directional Blur (1) / Motion Blur (4)
    float ang = radians(u_p[0].y);
    float len = radius * 1.4;
    vec2 dir = vec2(cos(ang), sin(ang)) * len / u_res;
    vec4 acc = vec4(0.0);
    float wsum = 0.0;
    for (int i = -10; i <= 10; i++) {
      float f = float(i) / 10.0;
      float w = exp(-f * f * 2.0);
      acc += sampleEdge(u_tex, v_uv + dir * f, edgeMode) * w;
      wsum += w;
    }
    vec4 outPx = acc / max(wsum, 0.0001);
    if (u_mode == 4) {
      vec4 prev = texture(u_prev, v_uv);
      outPx = mix(outPx, mix(prev, outPx, 0.65), 0.35);
    }
    fragColor = mix(base, outPx, mixAmt);
  } else if (u_mode == 2) {
    // Radial Spin Blur
    vec2 ctr = u_p[1].xy;
    float spinRad = radians(u_p[0].y) * 0.5;
    vec2 d = v_uv - ctr;
    vec4 acc = vec4(0.0);
    for (int i = -7; i <= 7; i++) {
      float a = spinRad * (float(i) / 7.0);
      mat2 rot = mat2(cos(a), -sin(a), sin(a), cos(a));
      acc += sampleEdge(u_tex, ctr + rot * d, edgeMode);
    }
    fragColor = mix(base, acc / 15.0, mixAmt);
  } else if (u_mode == 3) {
    // Zoom Blur
    vec2 ctr = u_p[1].xy;
    float zoomAmt = u_p[0].y * 0.006;
    vec2 d = v_uv - ctr;
    vec4 acc = vec4(0.0);
    for (int i = 0; i < 14; i++) {
      float s = 1.0 - zoomAmt * (float(i) / 13.0);
      acc += sampleEdge(u_tex, ctr + d * s, edgeMode);
    }
    fragColor = mix(base, acc / 14.0, mixAmt);
  } else if (u_mode == 5 || u_mode == 6 || u_mode == 7) {
    // Defocus (5), Bokeh (6), Lens Blur (7): golden-angle Fibonacci disc/polygon + highlight bloom gain
    float rad = max(radius, 0.5);
    float gain = (u_mode == 6) ? u_p[0].z : 1.15;
    float thresh = (u_mode == 6) ? u_p[0].w : 0.65;
    vec2 pxStep = rad / u_res;
    vec3 acc = vec3(0.0);
    float aAcc = 0.0;
    float wSum = 0.0;
    for (int i = 0; i < 24; i++) {
      float t = (float(i) + 0.5) / 24.0;
      float r = sqrt(t);
      float th = float(i) * 2.3999632;
      vec2 off = vec2(cos(th), sin(th)) * r * pxStep;
      vec4 sp = sampleEdge(u_tex, v_uv + off, edgeMode);
      float hl = max(0.0, luma(sp.rgb) - thresh);
      float w = 1.0 + hl * gain * 2.5;
      acc += sp.rgb * w;
      aAcc += sp.a * w;
      wSum += w;
    }
    fragColor = mix(base, vec4(clamp(acc / wSum, 0.0, 2.0), aAcc / wSum), mixAmt);
  } else {
    // Selective Focus (8): Tilt-Shift / Radial lens falloff blending base with blurred u_aux
    vec2 ctr = u_p[1].xy;
    float focalSz = max(u_p[0].y, 0.03);
    float falloff = max(u_p[0].z, 0.05);
    int fMode = int(u_p[0].w + 0.5);
    float dist = (fMode == 1)
      ? length((v_uv - ctr) * vec2(u_res.x / max(u_res.y, 1.0), 1.0))
      : abs(v_uv.y - ctr.y);
    float mask = smoothstep(focalSz * 0.5, focalSz * 0.5 + falloff, dist);
    vec4 b = texture(u_aux, v_uv);
    fragColor = mix(base, mix(base, b, mask), mixAmt);
  }
}
`;

export const CAT_DISTORT_FRAG = `#version 300 es
${GLSL_SHARED}
void main() {
  vec4 base = texture(u_tex, v_uv);
  float mixAmt = u_p[2].x;
  int edgeMode = int(u_p[2].y + 0.5);
  vec2 ctr = u_p[1].xy;
  vec2 aspect = vec2(u_res.x / max(u_res.y, 1.0), 1.0);
  vec2 uv = v_uv;
  vec4 result = base;

  if (u_mode == 0) {
    // Brown-Conrady Lens Distortion
    float k1 = u_p[0].x;
    float k2 = u_p[0].y;
    float zoom = max(u_p[0].z, 0.25);
    float chroma = u_p[0].w;
    vec2 d = (v_uv - ctr) * aspect / zoom;
    float r2 = dot(d, d);
    vec2 wr = d * (1.0 + k1 * (1.0 + chroma) * r2 + k2 * r2 * r2) / aspect + ctr;
    vec2 wg = d * (1.0 + k1 * r2 + k2 * r2 * r2) / aspect + ctr;
    vec2 wb = d * (1.0 + k1 * (1.0 - chroma) * r2 + k2 * r2 * r2) / aspect + ctr;
    result = vec4(
      sampleEdge(u_tex, wr, edgeMode).r,
      sampleEdge(u_tex, wg, edgeMode).g,
      sampleEdge(u_tex, wb, edgeMode).b,
      sampleEdge(u_tex, wg, edgeMode).a
    );
  } else if (u_mode == 1) {
    // Wave Distortion
    float amp = u_p[0].x / max(u_res.y, 1.0);
    float freq = u_p[0].y;
    float phase = u_p[0].z + u_time * u_p[0].w;
    float ang = radians(u_p[1].z);
    vec2 dir = vec2(cos(ang), sin(ang));
    vec2 perp = vec2(-dir.y, dir.x);
    float coord = dot(v_uv - 0.5, perp) * freq * 12.0 + phase;
    vec2 off = dir * sin(coord) * amp;
    result = sampleEdge(u_tex, v_uv + off, edgeMode);
  } else if (u_mode == 2 || u_mode == 3) {
    // Turbulence (2) & Heat Haze (3)
    float amt = u_p[0].x / max(u_res.x, 1.0);
    float scale = max(u_p[0].y, 0.5);
    float speed = u_p[0].z;
    float rise = (u_mode == 3) ? u_time * speed * 0.6 : 0.0;
    vec2 p = v_uv * scale + vec2(0.0, rise) + vec2(u_time * speed * 0.15);
    float nx = fbm(p, u_p[1].z) - 0.5;
    float ny = fbm(p + vec2(9.2, 4.3), u_p[1].z + 29.0) - 0.5;
    if (u_mode == 3) {
      float falloff = smoothstep(0.0, 1.0 - u_p[1].w * 0.6, v_uv.y);
      amt *= falloff;
    }
    result = sampleEdge(u_tex, v_uv + vec2(nx, ny) * amt * 2.0, edgeMode);
  } else if (u_mode == 4) {
    // Ripple
    float amp = u_p[0].x / max(u_res.y, 1.0);
    float waveLen = max(u_p[0].y / max(u_res.y, 1.0), 0.01);
    float speed = u_p[0].z;
    float damp = u_p[0].w;
    vec2 d = (v_uv - ctr) * aspect;
    float r = length(d);
    float s = sin(r / waveLen * TAU - u_time * speed * 3.0) * exp(-r * damp);
    vec2 n = (r > 0.0001) ? (d / r) : vec2(0.0);
    result = sampleEdge(u_tex, v_uv + (n / aspect) * s * amp, edgeMode);
  } else if (u_mode == 5) {
    // Displacement (luma gradient / procedural glass)
    vec2 px = 1.0 / u_res;
    float sx = u_p[0].x / u_res.x;
    float sy = u_p[0].y / u_res.y;
    float gx = luma(texture(u_tex, clamp(v_uv + vec2(px.x, 0.0), 0.0, 1.0)).rgb) -
               luma(texture(u_tex, clamp(v_uv - vec2(px.x, 0.0), 0.0, 1.0)).rgb);
    float gy = luma(texture(u_tex, clamp(v_uv + vec2(0.0, px.y), 0.0, 1.0)).rgb) -
               luma(texture(u_tex, clamp(v_uv - vec2(0.0, px.y), 0.0, 1.0)).rgb);
    result = sampleEdge(u_tex, v_uv + vec2(gx * sx * 4.0, gy * sy * 4.0), edgeMode);
  } else if (u_mode == 6) {
    // Spectral Chromatic Aberration
    float radAmt = u_p[0].x / max(u_res.x, 1.0);
    vec2 lat = u_p[0].yz / u_res;
    float falloff = max(u_p[0].w, 0.5);
    vec2 d = v_uv - ctr;
    float f = pow(length(d) * 1.414, falloff);
    vec2 shift = d * radAmt * f + lat;
    vec4 pr = sampleEdge(u_tex, v_uv + shift, edgeMode);
    vec4 pg = sampleEdge(u_tex, v_uv, edgeMode);
    vec4 pb = sampleEdge(u_tex, v_uv - shift, edgeMode);
    result = vec4(pr.r, pg.g, pb.b, pg.a);
  } else if (u_mode == 7) {
    // Equidistant Fisheye
    float strength = u_p[0].x;
    float zoom = max(u_p[0].y, 0.25);
    float chroma = u_p[0].z;
    vec2 d = (v_uv - ctr) * aspect / zoom;
    float r = length(d);
    float theta = r * PI * 0.5 * abs(strength);
    float warp = (r > 0.0001 && strength != 0.0)
      ? (strength > 0.0 ? sin(theta) / max(r, 0.001) : tan(min(theta, 1.45)) / max(r, 0.001)) * 0.65
      : 1.0;
    vec2 sr = ctr + (d * warp * (1.0 + chroma)) / aspect;
    vec2 sg = ctr + (d * warp) / aspect;
    vec2 sb = ctr + (d * warp * (1.0 - chroma)) / aspect;
    result = vec4(
      sampleEdge(u_tex, sr, edgeMode).r,
      sampleEdge(u_tex, sg, edgeMode).g,
      sampleEdge(u_tex, sb, edgeMode).b,
      sampleEdge(u_tex, sg, edgeMode).a
    );
  } else {
    // Pixel Distortion (8): tile scramble + mosaic
    vec2 block = max(u_p[0].xy, vec2(2.0)) / u_res;
    float disp = u_p[0].z / u_res.x;
    float mosMix = clamp(u_p[0].w, 0.0, 1.0);
    vec2 bid = floor(v_uv / block);
    float h = hash12(bid, floor(u_time * u_p[1].z) + u_p[1].w);
    vec2 centerUv = (bid + 0.5) * block;
    vec2 off = vec2((h - 0.5) * 2.0 * disp, (fract(h * 17.3) - 0.5) * disp);
    vec2 sampUv = mix(v_uv, centerUv, mosMix) + off;
    result = sampleEdge(u_tex, sampUv, edgeMode);
  }

  fragColor = mix(base, result, mixAmt);
}
`;

export const CAT_STYLIZE_FRAG = `#version 300 es
${GLSL_SHARED}
void main() {
  vec4 base = texture(u_tex, v_uv);
  float mixAmt = u_p[2].x;
  vec3 resRgb = base.rgb;
  float resA = base.a;

  if (u_mode == 0) {
    // Film Grain
    float amt = u_p[0].x * 0.25;
    float gScale = max(u_p[0].y, 0.5);
    float nR = vnoise(gl_FragCoord.xy / gScale + vec2(floor(u_time * 24.0) * 7.3), 11.0) - 0.5;
    float nG = vnoise(gl_FragCoord.xy / gScale + vec2(floor(u_time * 24.0) * 7.3), 37.0) - 0.5;
    float nB = vnoise(gl_FragCoord.xy / gScale + vec2(floor(u_time * 24.0) * 7.3), 91.0) - 0.5;
    float lum = luma(base.rgb);
    float response = 1.0 - pow(abs(lum * 2.0 - 1.0), 1.5) * 0.5;
    resRgb = clamp(base.rgb + vec3(nR, nG, nB) * amt * response, 0.0, 1.0);
  } else if (u_mode == 1) {
    // VHS Tracking + Tape Noise + Chroma Bleed + Scanlines
    float track = u_p[0].x;
    float snow = u_p[0].y;
    float bleed = u_p[0].z / max(u_res.x, 1.0);
    float scan = u_p[0].w;
    float tick = floor(u_time * 24.0);
    float rowNoise = hash12(vec2(floor(v_uv.y * u_res.y * 0.5), tick), 31.0);
    float headBand = smoothstep(0.08, 0.0, v_uv.y);
    float shift = ((rowNoise - 0.5) * 0.015 * track + headBand * 0.04 * track);
    vec2 uv = vec2(fract(v_uv.x + shift), v_uv.y);
    float r = texture(u_tex, clamp(uv + vec2(bleed * 12.0, 0.0), 0.0, 1.0)).r;
    float g = texture(u_tex, uv).g;
    float b = texture(u_tex, clamp(uv - vec2(bleed * 12.0, 0.0), 0.0, 1.0)).b;
    vec3 vhs = vec3(r, g, b);
    float sl = 1.0 - scan * 0.35 * (0.5 + 0.5 * sin(gl_FragCoord.y * PI));
    float sn = (hash12(gl_FragCoord.xy, tick) - 0.5) * snow * 0.45;
    resRgb = clamp(vhs * sl + sn, 0.0, 1.0);
  } else if (u_mode == 2) {
    // RGB Split
    float amt = u_p[0].x / max(u_res.x, 1.0);
    float ang = radians(u_p[0].y);
    vec2 d = vec2(cos(ang), sin(ang)) * amt;
    resRgb = vec3(
      texture(u_tex, clamp(v_uv + d, 0.0, 1.0)).r,
      base.g,
      texture(u_tex, clamp(v_uv - d, 0.0, 1.0)).b
    );
  } else if (u_mode == 3) {
    // Glitch
    float inten = u_p[0].x;
    float tears = u_p[0].y;
    float rgbShift = u_p[0].z / max(u_res.x, 1.0);
    float tick = floor(u_time * max(u_p[0].w, 1.0));
    float slice = floor(v_uv.y * 28.0);
    float h = hash12(vec2(slice, tick), 404.0);
    float tearOff = (h > 1.0 - tears * 0.65) ? (h - 0.5) * 0.16 * inten : 0.0;
    vec2 uv = vec2(fract(v_uv.x + tearOff), v_uv.y);
    float split = rgbShift * inten;
    resRgb = vec3(
      texture(u_tex, clamp(uv + vec2(split, 0.0), 0.0, 1.0)).r,
      texture(u_tex, uv).g,
      texture(u_tex, clamp(uv - vec2(split, 0.0), 0.0, 1.0)).b
    );
  } else if (u_mode == 4) {
    // Scanlines
    float inten = u_p[0].x;
    float pitch = max(u_p[0].y, 2.0);
    float sl = 0.5 + 0.5 * sin(gl_FragCoord.y * TAU / pitch);
    resRgb = base.rgb * (1.0 - inten * 0.65 * sl);
  } else if (u_mode == 5) {
    // Halftone dots
    float cell = max(u_p[0].x, 4.0);
    float ang = radians(u_p[0].y);
    mat2 rot = mat2(cos(ang), -sin(ang), sin(ang), cos(ang));
    vec2 pos = rot * gl_FragCoord.xy / cell;
    vec2 cellUv = fract(pos) - 0.5;
    float d = length(cellUv) * 1.414;
    float y = luma(base.rgb);
    float dotMask = smoothstep(y + 0.08, y - 0.08, d);
    resRgb = mix(vec3(0.05), base.rgb * 1.25, dotMask);
  } else if (u_mode == 6) {
    // Posterization
    float levels = max(u_p[0].x, 2.0);
    resRgb = floor(base.rgb * levels + 0.5) / levels;
  } else if (u_mode == 7 || u_mode == 8 || u_mode == 9) {
    // Edge Detection (7), Sketch (8), Cartoon (9)
    vec2 px = 1.0 / u_res;
    float tl = luma(texture(u_tex, clamp(v_uv + vec2(-px.x, -px.y), 0.0, 1.0)).rgb);
    float tr = luma(texture(u_tex, clamp(v_uv + vec2( px.x, -px.y), 0.0, 1.0)).rgb);
    float bl = luma(texture(u_tex, clamp(v_uv + vec2(-px.x,  px.y), 0.0, 1.0)).rgb);
    float br = luma(texture(u_tex, clamp(v_uv + vec2( px.x,  px.y), 0.0, 1.0)).rgb);
    float edge = length(vec2((tr + br) - (tl + bl), (bl + br) - (tl + tr))) * max(u_p[0].x, 1.0);
    if (u_mode == 7) {
      resRgb = clamp(edge * u_p[1].rgb, 0.0, 1.0);
    } else if (u_mode == 8) {
      float ink = clamp(1.0 - edge * 1.4, 0.0, 1.0);
      resRgb = mix(vec3(0.1), vec3(0.95, 0.93, 0.88), ink);
    } else {
      float lv = max(u_p[0].y, 3.0);
      vec3 cel = floor(base.rgb * lv + 0.5) / lv;
      resRgb = cel * clamp(1.0 - smoothstep(0.22, 0.55, edge), 0.0, 1.0);
    }
  }
  fragColor = mix(base, vec4(resRgb, resA), mixAmt);
}
`;

export const CAT_CINEMATIC_FRAG = `#version 300 es
${GLSL_SHARED}
void main() {
  vec4 base = texture(u_tex, v_uv);
  float mixAmt = u_p[2].x;
  vec3 resRgb = base.rgb;

  if (u_mode == 0) {
    // Film Damage: scratches + dust + flicker + warm sepia
    float scr = u_p[0].x;
    float dust = u_p[0].y;
    float flick = u_p[0].z;
    float sepia = u_p[0].w;
    float tick = floor(u_time * 24.0);
    float fMul = 1.0 + (hash12(vec2(tick, 1.0), 19.0) - 0.5) * 0.35 * flick;
    vec3 c = base.rgb * fMul;
    float y = luma(c);
    c = mix(c, vec3(y * 1.15, y * 0.96, y * 0.72), sepia * 0.65);
    float lineHash = hash12(vec2(floor(gl_FragCoord.x * 0.5), floor(tick / 3.0)), 77.0);
    if (lineHash > 1.0 - scr * 0.025) c = mix(c, vec3(0.95, 0.92, 0.82), 0.75 * scr);
    float dustHash = hash12(floor(gl_FragCoord.xy / 3.0), tick);
    if (dustHash > 1.0 - dust * 0.008) c *= 0.25;
    resRgb = clamp(c, 0.0, 1.0);
  } else if (u_mode == 1) {
    // Dust & Scratches cleanup (median-threshold impulse clamp)
    vec2 px = max(u_p[0].x, 1.0) / u_res;
    float thresh = u_p[0].y;
    vec3 n0 = texture(u_tex, clamp(v_uv + vec2(-px.x, 0.0), 0.0, 1.0)).rgb;
    vec3 n1 = texture(u_tex, clamp(v_uv + vec2( px.x, 0.0), 0.0, 1.0)).rgb;
    vec3 n2 = texture(u_tex, clamp(v_uv + vec2(0.0, -px.y), 0.0, 1.0)).rgb;
    vec3 n3 = texture(u_tex, clamp(v_uv + vec2(0.0,  px.y), 0.0, 1.0)).rgb;
    vec3 avg = (n0 + n1 + n2 + n3) * 0.25;
    float d = length(base.rgb - avg);
    if (d > thresh) resRgb = mix(base.rgb, avg, clamp((d - thresh) * 4.0, 0.0, 1.0));
  } else if (u_mode == 2) {
    // Light Flicker
    float amp = u_p[0].x;
    float freq = u_p[0].y;
    float bias = u_p[0].z;
    float wave = (vnoise(vec2(u_time * freq, 1.0), 404.0) - 0.5) * 2.0;
    float gain = pow(2.0, bias + wave * amp);
    resRgb = linToSrgb(srgbToLin(base.rgb) * gain);
  } else if (u_mode == 3) {
    // Cinematic Vignette
    float amt = u_p[0].x;
    float rad = max(u_p[0].y, 0.1);
    float soft = max(u_p[0].z, 0.05);
    float roundn = u_p[0].w;
    vec2 ctr = u_p[1].xy;
    vec2 p = abs((v_uv - ctr) * 2.0);
    float expP = 2.0 + (1.0 - roundn) * 5.0;
    float d = pow(pow(p.x, expP) + pow(p.y, expP), 1.0 / expP);
    float t = smoothstep(rad, rad + soft, d);
    vec3 tint = srgbToLin(u_p[3].rgb);
    vec3 lin = srgbToLin(base.rgb);
    vec3 outLin = (amt >= 0.0) ? mix(lin, tint, t * amt) : lin + t * (-amt) * 0.6;
    resRgb = linToSrgb(outLin);
  } else if (u_mode == 4) {
    // Film Gate aspect matte
    float targetRatio = max(u_p[0].x, 0.5);
    float srcRatio = u_res.x / max(u_res.y, 1.0);
    float halfH = (targetRatio >= srcRatio) ? (0.5 * srcRatio / targetRatio) : 0.5;
    float halfW = (targetRatio < srcRatio) ? (0.5 * targetRatio / srcRatio) : 0.5;
    vec2 p = abs(v_uv - vec2(0.5, 0.5 + u_p[0].z * 0.5));
    float dx = p.x - halfW;
    float dy = p.y - halfH;
    float m = smoothstep(0.008, -0.002, max(dx, dy));
    resRgb = mix(u_p[3].rgb, base.rgb, m);
  } else if (u_mode == 5) {
    // Photometric Exposure (EV stops + Contrast + Saturation + Temp)
    float gain = pow(2.0, u_p[0].x);
    float contrast = u_p[0].y;
    float sat = u_p[0].z;
    float temp = u_p[0].w;
    vec3 lin = srgbToLin(base.rgb) * gain * vec3(1.0 + temp * 0.28, 1.0, 1.0 - temp * 0.28);
    lin = 0.18 * pow(max(lin, vec3(0.0001)) / 0.18, vec3(contrast));
    float y = luma(lin);
    lin = max(vec3(0.0), mix(vec3(y), lin, sat));
    resRgb = linToSrgb(lin);
  } else if (u_mode == 6) {
    // Color Bleed
    float dist = max(u_p[0].x, 1.0) / max(u_res.x, 1.0);
    float str = u_p[0].y;
    float yOrig = dot(base.rgb, vec3(0.299, 0.587, 0.114));
    vec3 avg = vec3(0.0);
    for (int i = -4; i <= 4; i++) {
      avg += texture(u_tex, clamp(v_uv + vec2(dist * float(i) * 0.25, 0.0), 0.0, 1.0)).rgb;
    }
    avg /= 9.0;
    float yAvg = dot(avg, vec3(0.299, 0.587, 0.114));
    float cb = (avg.b - yAvg) * str;
    float cr = (avg.r - yAvg) * str;
    float r = clamp(yOrig + cr, 0.0, 1.0);
    float b = clamp(yOrig + cb, 0.0, 1.0);
    float g = clamp((yOrig - 0.299 * r - 0.114 * b) / 0.587, 0.0, 1.0);
    resRgb = vec3(r, g, b);
  } else {
    // Atmospheric Haze (7)
    float dens = u_p[0].x;
    vec3 hLin = srgbToLin(u_p[3].rgb);
    vec2 lPos = u_p[1].xy;
    float scatter = u_p[0].y;
    float mie = exp(-length(v_uv - lPos) * 3.0) * scatter;
    float mist = mix(1.0 - u_p[0].z * 0.5, 1.0 + u_p[0].z * 0.5, 1.0 - v_uv.y);
    float fogT = clamp(dens * mist * 0.78, 0.0, 0.96);
    vec3 lin = srgbToLin(base.rgb);
    resRgb = linToSrgb(mix(lin, hLin * (1.0 + mie), fogT));
  }
  fragColor = mix(base, vec4(resRgb, base.a), mixAmt);
}
`;

export const CAT_TRANSITION_FRAG = `#version 300 es
${GLSL_SHARED}
void main() {
  vec4 a = texture(u_tex, v_uv);
  vec4 b = texture(u_prev, v_uv); // Incoming B-Clip
  float t = clamp(u_p[0].x, 0.0, 1.0);
  int tMode = int(u_p[2].y + 0.5);
  float env = sin(t * PI);
  env = pow(max(env, 0.0), 1.15);

  vec4 mixed = a;
  if (tMode == 1) mixed = a * (1.0 - t);
  else if (tMode == 2) mixed = a * t;
  else if (tMode == 3) mixed = mix(a, b, t);

  if (u_mode == 0) {
    // Flash Transition
    float peak = u_p[0].y;
    vec3 fLin = srgbToLin(u_p[3].rgb);
    vec3 aLin = srgbToLin(mixed.rgb) * (1.0 + env * peak) + fLin * env * peak * 0.45;
    vec4 bloom = texture(u_aux, v_uv);
    vec3 outS = linToSrgb(aLin + bloom.rgb * env * 1.1);
    fragColor = vec4(clamp(outS, 0.0, 1.0), mixed.a);
  } else if (u_mode == 1) {
    // Light Sweep
    float ang = radians(u_p[0].y);
    float proj = dot(v_uv - 0.5, vec2(cos(ang), sin(ang)));
    float pos = -0.85 + t * 1.70;
    float soft = max(u_p[0].z, 0.02);
    float rev = smoothstep(pos + soft, pos - soft, proj);
    vec4 base = (tMode == 3) ? mix(a, b, rev) : (tMode == 1 ? a * (1.0 - rev) : a);
    float beam = exp(-pow((proj - pos) / max(u_p[0].w, 0.03), 2.0) * 3.5) * u_p[1].x * (0.35 + 0.65 * env);
    fragColor = compositeOptical(base, linToSrgb(srgbToLin(u_p[3].rgb) * beam), 1, 1.0, 1.0);
  } else if (u_mode == 2) {
    // Zoom Transition
    float zoomAmt = u_p[0].y;
    vec2 ctr = u_p[1].xy;
    float sA = 1.0 / max(1.0 + t * zoomAmt, 0.12);
    float sB = 1.0 / clamp(1.0 - (1.0 - t) * zoomAmt * 0.55, 0.18, 3.0);
    vec4 za = vec4(0.0);
    vec4 zb = vec4(0.0);
    for (int i = 0; i < 6; i++) {
      float f = (float(i) / 5.0 - 0.5) * env * 0.25;
      za += texture(u_tex, mirrorUv(ctr + (v_uv - ctr) * sA * (1.0 + f)));
      zb += texture(u_prev, mirrorUv(ctr + (v_uv - ctr) * sB * (1.0 + f)));
    }
    za /= 6.0; zb /= 6.0;
    fragColor = (tMode == 3) ? mix(za, zb, t) : mix(a, za, env);
  } else if (u_mode == 3) {
    // Glitch Transition
    float inten = u_p[0].y * env;
    float blk = hash12(floor(v_uv * 16.0), floor(t * 18.0));
    float cut = mix(t, step(t, blk), inten);
    float shift = (blk - 0.5) * 0.15 * inten;
    vec4 pa = texture(u_tex, fract(v_uv + vec2(shift, 0.0)));
    vec4 pb = texture(u_prev, fract(v_uv - vec2(shift, 0.0)));
    fragColor = (tMode == 3) ? mix(pa, pb, cut) : mix(pa, pb * 0.0, cut);
  } else if (u_mode == 4) {
    // Radial Wipe
    vec2 d = v_uv - u_p[1].xy;
    float theta = fract((atan(d.y, d.x) - radians(u_p[0].y)) / TAU);
    float feather = max(u_p[0].z, 0.005);
    float rev = smoothstep(t + feather, t - feather, theta);
    fragColor = (tMode == 3) ? mix(a, b, rev) : a * (1.0 - rev);
  } else if (u_mode == 5) {
    // Dissolve (Optical / Film Dip / Burn)
    float n = vnoise(v_uv * 8.0, 303.0);
    float burn = smoothstep(t - 0.1, t + 0.1, n);
    fragColor = (tMode == 3) ? mix(a, b, t) : a * mix(1.0 - t, burn, 0.35);
  } else if (u_mode == 6) {
    // Whip Blur Transition using pre-blurred u_aux
    fragColor = mix(mixed, texture(u_aux, v_uv), env);
  } else {
    // Swirl Distortion Transition
    vec2 d = v_uv - u_p[1].xy;
    float ang = u_p[0].y * env * clamp(1.0 - length(d), 0.0, 1.0);
    mat2 rot = mat2(cos(ang), -sin(ang), sin(ang), cos(ang));
    vec4 pa = texture(u_tex, mirrorUv(u_p[1].xy + rot * d));
    vec4 pb = texture(u_prev, mirrorUv(u_p[1].xy + transpose(rot) * d));
    fragColor = (tMode == 3) ? mix(pa, pb, t) : pa;
  }
}
`;

/** Maps exact effect ID -> { catShader, mode, needsBlurPrepass, isGlowPrepass } */
export function resolveEffectShaderSpec(effectId) {
  const parts = effectId.replace('com.vampire.vfx.', '').split('.');
  const cat = parts[0];
  const slug = parts[1];

  const maps = {
    light: {
      advanced_glow: 0, cinematic_bloom: 1, neon_glow: 2, light_rays: 3, light_leaks: 4,
      lens_flare: 5, streaks: 6, glare: 7, starburst: 8, soft_light: 9,
    },
    blur: {
      gaussian_blur: 0, directional_blur: 1, radial_blur: 2, zoom_blur: 3, motion_blur: 4,
      defocus: 5, bokeh: 6, lens_blur: 7, selective_focus: 8,
    },
    distort: {
      lens_distortion: 0, wave_distortion: 1, turbulence: 2, heat_haze: 3, ripple: 4,
      displacement: 5, chromatic_aberration: 6, fisheye: 7, pixel_distortion: 8,
    },
    stylize: {
      film_grain: 0, vhs: 1, rgb_split: 2, glitch: 3, scanlines: 4,
      halftone: 5, posterization: 6, edge_detection: 7, sketch: 8, cartoon: 9,
    },
    cinematic: {
      film_damage: 0, dust_and_scratches: 1, light_flicker: 2, vignette: 3,
      film_gate: 4, exposure: 5, color_bleed: 6, atmospheric_haze: 7,
    },
    transition: {
      flash: 0, light_sweep: 1, zoom: 2, glitch: 3,
      radial_wipe: 4, dissolve: 5, blur: 6, distortion: 7,
    },
  };

  const mode = maps[cat]?.[slug] ?? 0;
  const needsGlowAux = cat === 'light' || (cat === 'transition' && slug === 'flash');
  const needsBlurAux =
    (cat === 'blur' && (slug === 'gaussian_blur' || slug === 'selective_focus')) ||
    (cat === 'transition' && slug === 'blur');
  return { cat, slug, mode, needsGlowAux, needsBlurAux };
}

/** Packs parameter values into the 8 vec4 uniforms (32 floats) expected by each category shader. */
export function packShaderUniforms(effectId, paramObj, width, height) {
  const arr = new Float32Array(32); // 8 * vec4
  const get = (k, d = 0) => (paramObj[k] !== undefined ? Number(paramObj[k]) : d);
  const getCol = (k, d) => Array.isArray(paramObj[k]) ? paramObj[k] : d;
  const getPt = (k, d) => Array.isArray(paramObj[k]) ? paramObj[k] : d;

  const { cat, slug } = resolveEffectShaderSpec(effectId);
  const mix = get('mix', 100) / 100;

  // Defaults shared across categories
  arr[8] = mix; // u_p[2].x = mixAmt

  if (cat === 'light') {
    const col = getCol('color', getCol('tint', getCol('primary_color', getCol('color_a', [1, 0.94, 0.86, 1]))));
    const col2 = getCol('fringe_color', getCol('color_b', [0.28, 0.45, 1.0, 1.0]));
    const pt = getPt('center', getPt('position', [0.35, 0.30]));
    arr[0] = get('threshold', 0.38);
    arr[1] = get('knee', 0.35);
    arr[2] = get('saturation', 1.15);
    arr[3] = get('intensity', get('brightness', get('strength', 1.6)));
    arr[4] = col[0]; arr[5] = col[1]; arr[6] = col[2]; arr[7] = col[3] ?? 1.0;
    arr[9] = get('blend_mode', 1);
    arr[10] = get('affect_alpha', 100) / 100;
    arr[11] = get('length', get('size', get('spread', get('scale', get('edge_boost', 1.0)))));
    if (slug === 'light_rays') arr[11] = get('length', 65) / 100;
    if (slug === 'streaks' || slug === 'glare' || slug === 'starburst') arr[11] = get('length', get('size', get('spike_length', 95)));
    arr[12] = pt[0]; arr[13] = pt[1];
    arr[14] = get('decay', get('chromatic', get('angle', 0.92)));
    arr[15] = get('points', get('rays', get('speed', get('warmth', 6.0))));
    if (slug === 'neon_glow') {
      arr[12] = col2[0]; arr[13] = col2[1]; arr[14] = col2[2];
    }
    if (slug === 'advanced_glow') arr[12] = get('show', 0);
    arr[16] = get('seed', 77);
    arr[17] = col2[0]; arr[18] = col2[1]; arr[19] = col2[2];
  } else if (cat === 'blur') {
    const pt = getPt('center', [0.5, 0.5]);
    arr[0] = get('radius', get('blur_radius', get('length', 14.0)));
    arr[1] = get('angle', get('amount', get('focal_size', 25.0)));
    arr[2] = get('highlight_gain', get('falloff', 1.3));
    arr[3] = get('threshold', get('mode', 0.65));
    arr[4] = pt[0]; arr[5] = pt[1];
    arr[9] = get('edge_mode', 2);
  } else if (cat === 'distort') {
    const pt = getPt('center', [0.5, 0.5]);
    arr[0] = get('k1', get('amplitude', get('amount', get('intensity', get('shift_x', get('radial_amount', get('strength', get('block_x', 18.0))))))));
    arr[1] = get('k2', get('wavelength', get('frequency', get('scale', get('shift_y', get('lateral_x', get('zoom', get('block_y', 12.0))))))));
    arr[2] = get('zoom', get('phase', get('speed', get('lateral_y', get('chroma', get('disp', 0.0))))));
    arr[3] = get('chroma', get('speed', get('damping', get('falloff', get('mosaic_mix', 0.1)))));
    if (slug === 'pixel_distortion') arr[3] = get('mosaic_mix', 45) / 100;
    arr[4] = pt[0]; arr[5] = pt[1];
    arr[6] = get('angle', get('seed', get('rise_speed', 0.0)));
    arr[7] = get('falloff_top', get('seed', 0.15));
    arr[9] = get('edge_mode', 1);
  } else if (cat === 'stylize') {
    const col = getCol('edge_color', [0.25, 0.85, 1.0, 1.0]);
    arr[0] = get('amount', get('tracking_error', get('intensity', get('strength', get('dot_size', get('levels', 32.0))))));
    if (slug === 'film_grain' || slug === 'vhs' || slug === 'glitch' || slug === 'scanlines') {
      arr[0] = get('amount', get('tracking_error', get('intensity', 40.0))) / 100;
    }
    arr[1] = get('size', get('tape_noise', get('angle', get('slice_tears', get('spacing', get('levels', 4.0))))));
    if (slug === 'vhs' || slug === 'glitch') arr[1] /= 100;
    arr[2] = get('chroma_bleed', get('rgb_shift', 24.0));
    arr[3] = get('scanlines', get('speed', 45.0)) / (slug === 'vhs' ? 100 : 1);
    arr[4] = col[0]; arr[5] = col[1]; arr[6] = col[2];
  } else if (cat === 'cinematic') {
    const pt = getPt('center', getPt('light_pos', [0.5, 0.5]));
    const col = getCol('tint', getCol('matte_color', getCol('haze_color', [0.02, 0.01, 0.04, 1.0])));
    arr[0] = get('scratches', get('radius', get('amplitude', get('amount', get('custom_ratio', get('exposure_ev', get('distance', get('density', 35.0))))))));
    if (slug === 'film_damage' || slug === 'vignette' || slug === 'atmospheric_haze') arr[0] /= 100;
    if (slug === 'film_gate') {
      const ratios = [2.39, 2.0, 1.85, 1.3333, get('custom_ratio', 2.39)];
      arr[0] = ratios[Math.round(get('aspect_preset', 0))] || 2.39;
    }
    arr[1] = get('dust', get('threshold', get('frequency', get('radius', get('contrast', get('strength', get('scatter', 0.78)))))));
    if (slug === 'film_damage') arr[1] /= 100;
    arr[2] = get('flicker', get('softness', get('bias', get('offset_y', get('saturation', get('height_falloff', 0.55))))));
    if (slug === 'film_damage') arr[2] /= 100;
    arr[3] = get('sepia', get('roundness', get('temperature', 0.0)));
    if (slug === 'film_damage') arr[3] /= 100;
    arr[4] = pt[0]; arr[5] = pt[1];
    arr[12] = col[0]; arr[13] = col[1]; arr[14] = col[2]; arr[15] = col[3] ?? 1.0;
  } else if (cat === 'transition') {
    const pt = getPt('center', [0.5, 0.5]);
    const col = getCol('flash_color', getCol('beam_color', getCol('edge_color', getCol('burn_color', [1, 0.94, 0.86, 1]))));
    arr[0] = get('progress', 50) / 100;
    arr[1] = get('peak_brightness', get('angle', get('zoom_amount', get('intensity', get('start_angle', get('max_blur', get('swirl', 2.0)))))));
    if (slug === 'glitch') arr[1] /= 100;
    arr[2] = get('softness', get('feather', get('radial_blur', 0.14)));
    arr[3] = get('beam_width', get('pinch', 0.24));
    arr[4] = pt[0]; arr[5] = pt[1];
    arr[6] = get('intensity', 2.4);
    arr[9] = get('mode', slug === 'flash' ? 0 : 3);
    arr[12] = col[0]; arr[13] = col[1]; arr[14] = col[2]; arr[15] = col[3] ?? 1.0;
  }

  return {
    uniformVecs: arr,
    blurRadius: get('radius', get('blur_radius', get('glow_radius', get('max_blur', 36)))) * (width / 960),
    threshold: get('threshold', 0.38),
    knee: get('knee', 0.35),
    saturation: get('saturation', 1.15),
    tint: getCol('color', getCol('tint', getCol('primary_color', getCol('flash_color', [1, 0.94, 0.86, 1])))),
  };
}
