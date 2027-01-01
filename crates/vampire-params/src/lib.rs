//! Parameter schema, validation, EffectCraft manifest generation, and ABI flat-array decoding.

/// Parameter control types supported by EffectCraft WebAssembly ABI 1 & 2.
#[derive(Debug, Clone)]
pub enum ParamKind {
    Slider {
        default: f64,
        min: f64,
        max: f64,
        slider_min: f64,
        slider_max: f64,
        decimals: u8,
    },
    Angle {
        default: f64,
    },
    Checkbox {
        default: bool,
    },
    Popup {
        options: &'static [&'static str],
        default: usize,
    },
    /// Normalized `[0..1]` default in manifest; arrives in buffer pixels at render time.
    Point {
        default: [f64; 2],
    },
    /// RGBA `0..1` color.
    Color {
        default: [f64; 4],
    },
}

#[derive(Debug, Clone)]
pub struct ParamDef {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: ParamKind,
}

impl ParamDef {
    pub const fn slider(
        id: &'static str,
        name: &'static str,
        default: f64,
        min: f64,
        max: f64,
        slider_min: f64,
        slider_max: f64,
        decimals: u8,
    ) -> Self {
        Self {
            id,
            name,
            kind: ParamKind::Slider {
                default,
                min,
                max,
                slider_min,
                slider_max,
                decimals,
            },
        }
    }

    pub const fn angle(id: &'static str, name: &'static str, default: f64) -> Self {
        Self {
            id,
            name,
            kind: ParamKind::Angle { default },
        }
    }

    pub const fn checkbox(id: &'static str, name: &'static str, default: bool) -> Self {
        Self {
            id,
            name,
            kind: ParamKind::Checkbox { default },
        }
    }

    pub const fn popup(
        id: &'static str,
        name: &'static str,
        options: &'static [&'static str],
        default: usize,
    ) -> Self {
        Self {
            id,
            name,
            kind: ParamKind::Popup { options, default },
        }
    }

    pub const fn point(id: &'static str, name: &'static str, default: [f64; 2]) -> Self {
        Self {
            id,
            name,
            kind: ParamKind::Point { default },
        }
    }

    pub const fn color(id: &'static str, name: &'static str, default: [f64; 4]) -> Self {
        Self {
            id,
            name,
            kind: ParamKind::Color { default },
        }
    }

    /// Number of `f64` slots consumed in EffectCraft's flat parameter array.
    pub const fn flat_slots(&self) -> usize {
        match self.kind {
            ParamKind::Slider { .. }
            | ParamKind::Angle { .. }
            | ParamKind::Checkbox { .. }
            | ParamKind::Popup { .. } => 1,
            ParamKind::Point { .. } => 2,
            ParamKind::Color { .. } => 4,
        }
    }
}

/// Complete manifest metadata for a VAMPIRE effect plugin.
#[derive(Debug, Clone)]
pub struct EffectManifest {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub version: &'static str,
    pub author: &'static str,
    pub description: &'static str,
    pub abi_version: i32,
    pub params: &'static [ParamDef],
}

impl EffectManifest {
    pub fn total_flat_slots(&self) -> usize {
        self.params.iter().map(ParamDef::flat_slots).sum()
    }

    /// Generates default flattened `f64` parameters scaled for `(width, height)` buffer pixels.
    pub fn default_flat_params(&self, width: usize, height: usize) -> Vec<f64> {
        let mut out = Vec::with_capacity(self.total_flat_slots());
        let wf = width as f64;
        let hf = height as f64;
        for p in self.params {
            match p.kind {
                ParamKind::Slider { default, .. } => out.push(default),
                ParamKind::Angle { default } => out.push(default),
                ParamKind::Checkbox { default } => out.push(if default { 1.0 } else { 0.0 }),
                ParamKind::Popup { default, .. } => out.push(default as f64),
                ParamKind::Point { default } => {
                    out.push(default[0] * wf);
                    out.push(default[1] * hf);
                }
                ParamKind::Color { default } => out.extend_from_slice(&default),
            }
        }
        out
    }

    /// Emits an EffectCraft-compatible JSON manifest string (with zero external JSON dependencies).
    pub fn to_manifest_json(&self) -> String {
        let mut s = String::with_capacity(1024);
        s.push_str("{\"api\":1,\"id\":\"");
        push_escaped(&mut s, self.id);
        s.push_str("\",\"name\":\"");
        push_escaped(&mut s, self.name);
        s.push_str("\",\"category\":\"");
        push_escaped(&mut s, self.category);
        s.push_str("\",\"version\":\"");
        push_escaped(&mut s, self.version);
        s.push_str("\",\"author\":\"");
        push_escaped(&mut s, self.author);
        s.push_str("\",\"description\":\"");
        push_escaped(&mut s, self.description);
        s.push_str("\",\"params\":[");

        for (i, p) in self.params.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str("{\"id\":\"");
            push_escaped(&mut s, p.id);
            s.push_str("\",\"name\":\"");
            push_escaped(&mut s, p.name);
            s.push('"');
            match p.kind {
                ParamKind::Slider {
                    default,
                    min,
                    max,
                    slider_min,
                    slider_max,
                    decimals,
                } => {
                    use std::fmt::Write;
                    let _ = write!(
                        s,
                        ",\"type\":\"slider\",\"default\":{default},\"min\":{min},\"max\":{max},\"sliderMin\":{slider_min},\"sliderMax\":{slider_max},\"decimals\":{decimals}"
                    );
                }
                ParamKind::Angle { default } => {
                    use std::fmt::Write;
                    let _ = write!(s, ",\"type\":\"angle\",\"default\":{default}");
                }
                ParamKind::Checkbox { default } => {
                    let b = if default { "true" } else { "false" };
                    s.push_str(",\"type\":\"checkbox\",\"default\":");
                    s.push_str(b);
                }
                ParamKind::Popup { options, default } => {
                    s.push_str(",\"type\":\"popup\",\"options\":[");
                    for (oi, opt) in options.iter().enumerate() {
                        if oi > 0 {
                            s.push(',');
                        }
                        s.push('"');
                        push_escaped(&mut s, opt);
                        s.push('"');
                    }
                    use std::fmt::Write;
                    let _ = write!(s, "],\"default\":{default}");
                }
                ParamKind::Point { default } => {
                    use std::fmt::Write;
                    let _ = write!(
                        s,
                        ",\"type\":\"point\",\"default\":[{},{}]",
                        default[0], default[1]
                    );
                }
                ParamKind::Color { default } => {
                    use std::fmt::Write;
                    let _ = write!(
                        s,
                        ",\"type\":\"color\",\"default\":[{},{},{},{}]",
                        default[0], default[1], default[2], default[3]
                    );
                }
            }
            s.push('}');
        }
        s.push_str("]}");
        s
    }
}

fn push_escaped(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
}

/// Cursor-based reader over EffectCraft's flat `f64` parameter slice.
pub struct FlatReader<'a> {
    data: &'a [f64],
    pos: usize,
}

impl<'a> FlatReader<'a> {
    pub fn new(data: &'a [f64]) -> Self {
        Self { data, pos: 0 }
    }

    #[inline]
    pub fn f32(&mut self, default: f32) -> f32 {
        if self.pos < self.data.len() {
            let v = self.data[self.pos];
            self.pos += 1;
            if v.is_finite() { v as f32 } else { default }
        } else {
            default
        }
    }

    #[inline]
    pub fn f32_clamped(&mut self, default: f32, min: f32, max: f32) -> f32 {
        self.f32(default).clamp(min, max)
    }

    #[inline]
    pub fn angle(&mut self, default_deg: f32) -> f32 {
        self.f32(default_deg).to_radians()
    }

    #[inline]
    pub fn bool(&mut self, default: bool) -> bool {
        if self.pos < self.data.len() {
            let v = self.data[self.pos];
            self.pos += 1;
            v != 0.0
        } else {
            default
        }
    }

    #[inline]
    pub fn index(&mut self, default: i32) -> i32 {
        if self.pos < self.data.len() {
            let v = self.data[self.pos];
            self.pos += 1;
            if v.is_finite() {
                v.round() as i32
            } else {
                default
            }
        } else {
            default
        }
    }

    #[inline]
    pub fn point(&mut self, default: [f32; 2]) -> [f32; 2] {
        let x = self.f32(default[0]);
        let y = self.f32(default[1]);
        [x, y]
    }

    #[inline]
    pub fn color(&mut self, default: [f32; 4]) -> [f32; 4] {
        [
            self.f32(default[0]).clamp(0.0, 10.0),
            self.f32(default[1]).clamp(0.0, 10.0),
            self.f32(default[2]).clamp(0.0, 10.0),
            self.f32(default[3]).clamp(0.0, 1.0),
        ]
    }
}
