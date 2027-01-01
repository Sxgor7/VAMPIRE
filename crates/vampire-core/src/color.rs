//! Color space conversions, premultiplication, luminance, HSL, and compositing blend modes.

/// Working color transfer mode for optical effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorSpace {
    Srgb,
    Linear,
}

/// How optical effects modify the alpha channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlphaMode {
    /// Leave source alpha untouched (standard for stylize/color effects).
    Preserve,
    /// Add optical energy to alpha so glows/flares stay visible over transparency.
    AddEnergy,
    /// Treat output as opaque (alpha = 1.0).
    Opaque,
}

/// Compositing blend modes shared across VAMPIRE Light, Stylize, and Transition effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BlendMode {
    Normal = 0,
    Screen = 1,
    Add = 2,
    Multiply = 3,
    Lighten = 4,
    SoftLight = 5,
    Overlay = 6,
    ColorDodge = 7,
}

impl BlendMode {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            0 => Self::Normal,
            1 => Self::Screen,
            2 => Self::Add,
            3 => Self::Multiply,
            4 => Self::Lighten,
            5 => Self::SoftLight,
            6 => Self::Overlay,
            7 => Self::ColorDodge,
            _ => Self::Screen,
        }
    }
}

/// Clamp scalar to `[0.0, 1.0]`.
#[inline]
pub fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

/// Rec.709 relative luminance.
#[inline]
pub fn luma(rgb: [f32; 3]) -> f32 {
    0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
}

/// Un-premultiplies a premultiplied RGBA pixel safely. Zero-alpha pixels yield `[0,0,0]`.
#[inline]
pub fn unpremul(p: [f32; 4]) -> ([f32; 3], f32) {
    let a = p[3];
    if a <= 1e-6 {
        ([0.0, 0.0, 0.0], 0.0)
    } else {
        let inv = 1.0 / a;
        ([p[0] * inv, p[1] * inv, p[2] * inv], a)
    }
}

/// Premultiplies straight RGB with alpha, keeping finite non-negative values.
#[inline]
pub fn premul(rgb: [f32; 3], a: f32) -> [f32; 4] {
    let sa = if a.is_finite() { a.clamp(0.0, 1.0) } else { 0.0 };
    [
        if rgb[0].is_finite() { (rgb[0] * sa).max(0.0) } else { 0.0 },
        if rgb[1].is_finite() { (rgb[1] * sa).max(0.0) } else { 0.0 },
        if rgb[2].is_finite() { (rgb[2] * sa).max(0.0) } else { 0.0 },
        sa,
    ]
}

/// Fast sRGB -> Linear transfer preserving HDR values > 1.0 smoothly without expensive powf in WASM.
#[inline]
pub fn srgb_to_linear_ch(c: f32) -> f32 {
    let v = c.max(0.0);
    if v <= 0.04045 {
        v * (1.0 / 12.92)
    } else if v <= 1.5 {
        // Accurate rational approximation of ((v+0.055)/1.055)^2.4 (max error < 0.0015)
        let x = (v + 0.055) * (1.0 / 1.055);
        x * x * (0.645 + 0.355 * x)
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Fast Linear -> sRGB transfer preserving HDR values > 1.0 smoothly.
#[inline]
pub fn linear_to_srgb_ch(c: f32) -> f32 {
    let v = c.max(0.0);
    if v <= 0.0031308 {
        v * 12.92
    } else if v <= 2.0 {
        let s1 = v.sqrt();
        let s2 = s1.sqrt();
        let s4 = s2.sqrt();
        // ~v^(1/2.4) = v^0.416667 ≈ blend of v^0.5 and v^0.375
        let approx = 0.333 * s1 + 0.667 * (s2 * s4);
        1.055 * approx - 0.055
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

#[inline]
pub fn srgb_to_linear(rgb: [f32; 3]) -> [f32; 3] {
    [
        srgb_to_linear_ch(rgb[0]),
        srgb_to_linear_ch(rgb[1]),
        srgb_to_linear_ch(rgb[2]),
    ]
}

#[inline]
pub fn linear_to_srgb(rgb: [f32; 3]) -> [f32; 3] {
    [
        linear_to_srgb_ch(rgb[0]),
        linear_to_srgb_ch(rgb[1]),
        linear_to_srgb_ch(rgb[2]),
    ]
}

/// Soft filmic shoulder rolloff for overbright values above knee without harsh clipping.
#[inline]
pub fn soft_shoulder(x: f32, knee: f32) -> f32 {
    if x <= knee {
        x
    } else {
        let excess = x - knee;
        knee + excess / (1.0 + excess)
    }
}

/// Adjusts color saturation in linear or perceptual RGB around Rec.709 luma.
#[inline]
pub fn adjust_saturation(rgb: [f32; 3], sat: f32) -> [f32; 3] {
    let y = luma(rgb);
    [
        (y + (rgb[0] - y) * sat).max(0.0),
        (y + (rgb[1] - y) * sat).max(0.0),
        (y + (rgb[2] - y) * sat).max(0.0),
    ]
}

/// Converts straight RGB `[0..1]` to `[H (0..1), S (0..1), L (0..1)]`.
pub fn rgb_to_hsl(rgb: [f32; 3]) -> [f32; 3] {
    let r = rgb[0].clamp(0.0, 1.0);
    let g = rgb[1].clamp(0.0, 1.0);
    let b = rgb[2].clamp(0.0, 1.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = 0.5 * (max + min);
    let d = max - min;
    if d <= 1e-6 {
        return [0.0, 0.0, l];
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min).max(1e-6)
    } else {
        d / (max + min).max(1e-6)
    };
    let mut h = if (max - r).abs() < 1e-6 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-6 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h /= 6.0;
    [h.fract(), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0)]
}

#[inline]
fn hue_to_rgb(p: f32, q: f32, mut t: f32) -> f32 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 0.5 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    }
}

/// Converts HSL `[H, S, L]` in `[0..1]` back to straight RGB `[0..1]`.
pub fn hsl_to_rgb(hsl: [f32; 3]) -> [f32; 3] {
    let h = hsl[0].rem_euclid(1.0);
    let s = hsl[1].clamp(0.0, 1.0);
    let l = hsl[2].clamp(0.0, 1.0);
    if s <= 1e-6 {
        return [l, l, l];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    [
        hue_to_rgb(p, q, h + 1.0 / 3.0),
        hue_to_rgb(p, q, h),
        hue_to_rgb(p, q, h - 1.0 / 3.0),
    ]
}

/// Blends an optical energy color (`fx`) over base RGB (`base`), both straight or additive-safe.
#[inline]
pub fn blend_rgb(base: [f32; 3], fx: [f32; 3], mode: BlendMode) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    for i in 0..3 {
        let b = base[i].max(0.0);
        let f = fx[i].max(0.0);
        out[i] = match mode {
            BlendMode::Normal => f,
            BlendMode::Add => b + f,
            BlendMode::Screen => {
                // HDR-safe screen: normal screen on [0,1], smoothly additive above 1.
                if b <= 1.0 && f <= 1.0 {
                    1.0 - (1.0 - b) * (1.0 - f)
                } else {
                    b.max(f) + (b.min(f) * 0.5)
                }
            }
            BlendMode::Multiply => b * f,
            BlendMode::Lighten => b.max(f),
            BlendMode::SoftLight => {
                let bc = b.clamp(0.0, 1.0);
                let fc = f.clamp(0.0, 1.0);
                let sl = (1.0 - 2.0 * fc) * bc * bc + 2.0 * fc * bc;
                sl + (b - bc) + (f - fc) * 0.35
            }
            BlendMode::Overlay => {
                let bc = b.clamp(0.0, 1.0);
                let fc = f.clamp(0.0, 1.0);
                let ov = if bc < 0.5 {
                    2.0 * bc * fc
                } else {
                    1.0 - 2.0 * (1.0 - bc) * (1.0 - fc)
                };
                ov + (b - bc) + (f - fc) * 0.35
            }
            BlendMode::ColorDodge => {
                let denom = (1.0 - f.min(0.995)).max(0.005);
                b / denom
            }
        };
    }
    out
}

/// Composites an additive/screened optical glow buffer over premultiplied `dst`,
/// preserving alpha cleanly or expanding alpha proportional to `affect_alpha` (`0..1`).
#[inline]
pub fn composite_optical_premul(
    src_premul: [f32; 4],
    fx_linear_rgb: [f32; 3],
    mode: BlendMode,
    affect_alpha: f32,
    mix: f32,
) -> [f32; 4] {
    let (base_rgb, base_a) = unpremul(src_premul);
    let base_lin = srgb_to_linear(base_rgb);

    let blended_lin = match mode {
        BlendMode::Normal => {
            // Normal optical overlay mixes energy over existing plate.
            [
                fx_linear_rgb[0].max(0.0),
                fx_linear_rgb[1].max(0.0),
                fx_linear_rgb[2].max(0.0),
            ]
        }
        _ => blend_rgb(base_lin, fx_linear_rgb, mode),
    };

    let out_lin = [
        base_lin[0] + (blended_lin[0] - base_lin[0]) * mix,
        base_lin[1] + (blended_lin[1] - base_lin[1]) * mix,
        base_lin[2] + (blended_lin[2] - base_lin[2]) * mix,
    ];
    let fx_energy = luma(fx_linear_rgb).clamp(0.0, 1.0);
    let out_a = if mode == BlendMode::Multiply {
        base_a
    } else {
        (base_a + fx_energy * affect_alpha * mix * (1.0 - base_a)).clamp(0.0, 1.0)
    };
    let out_srgb = linear_to_srgb(out_lin);
    premul(out_srgb, out_a)
}
