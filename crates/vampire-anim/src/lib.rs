//! Keyframe animation tracks, cubic Bezier interpolation, and transition envelopes.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interpolation {
    Linear,
    Bezier,
    EaseInOut,
    Hold,
}

#[derive(Debug, Clone, Copy)]
pub struct BezierEase {
    /// Outgoing/incoming influence in `(0.1..=100.0)` percent.
    pub out_influence: f64,
    pub in_influence: f64,
}

impl Default for BezierEase {
    fn default() -> Self {
        Self {
            out_influence: 45.0,
            in_influence: 45.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Keyframe {
    pub time: f64,
    pub value: Vec<f64>,
    pub interpolation: Interpolation,
    pub ease: BezierEase,
}

/// Evaluates an ascending-time keyframe track at `time` (seconds).
pub fn evaluate_track(keys: &[Keyframe], default_value: &[f64], time: f64) -> Vec<f64> {
    if keys.is_empty() {
        return default_value.to_vec();
    }
    if keys.len() == 1 || time <= keys[0].time {
        return keys[0].value.clone();
    }
    let last = &keys[keys.len() - 1];
    if time >= last.time {
        return last.value.clone();
    }

    let mut idx = 0usize;
    for i in 0..(keys.len() - 1) {
        if time >= keys[i].time && time <= keys[i + 1].time {
            idx = i;
            break;
        }
    }
    let k0 = &keys[idx];
    let k1 = &keys[idx + 1];
    let dt = (k1.time - k0.time).max(1e-9);
    let u = ((time - k0.time) / dt).clamp(0.0, 1.0);

    let factor = match k0.interpolation {
        Interpolation::Hold => 0.0,
        Interpolation::Linear => u,
        Interpolation::EaseInOut => u * u * (3.0 - 2.0 * u),
        Interpolation::Bezier => {
            let p1x = (k0.ease.out_influence / 100.0).clamp(0.01, 1.0);
            let p2x = 1.0 - (k1.ease.in_influence / 100.0).clamp(0.01, 1.0);
            solve_cubic_bezier_y(u, p1x, 0.0, p2x, 1.0)
        }
    };

    let n = k0.value.len().min(k1.value.len());
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push(k0.value[i] + (k1.value[i] - k0.value[i]) * factor);
    }
    out
}

/// Solves cubic Bezier X(t) = u via Newton-Raphson + bisection, then returns Y(t).
fn solve_cubic_bezier_y(u: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let mut lo = 0.0f64;
    let mut hi = 1.0f64;
    let mut t = u;
    for _ in 0..12 {
        let x = cubic_sample(t, x1, x2);
        if (x - u).abs() < 1e-6 {
            break;
        }
        if x < u {
            lo = t;
        } else {
            hi = t;
        }
        t = 0.5 * (lo + hi);
    }
    cubic_sample(t, y1, y2).clamp(0.0, 1.0)
}

#[inline]
fn cubic_sample(t: f64, p1: f64, p2: f64) -> f64 {
    let u = 1.0 - t;
    3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t
}

/// Computes shaped transition progress in `[0..1]` with `slow_in` and `slow_out` `[0..1]`.
#[inline]
pub fn shape_transition_progress(progress_01: f32, slow_in: f32, slow_out: f32) -> f32 {
    let t = progress_01.clamp(0.0, 1.0);
    let si = slow_in.clamp(0.0, 0.95);
    let so = slow_out.clamp(0.0, 0.95);
    if si <= 1e-4 && so <= 1e-4 {
        return t;
    }
    let x1 = (0.33 * si).clamp(0.01, 0.95);
    let x2 = (1.0 - 0.33 * so).clamp(0.05, 0.99);
    solve_cubic_bezier_y(t as f64, x1 as f64, 0.0, x2 as f64, 1.0) as f32
}

/// Symmetric midpoint peak envelope (`0` at edges `0.0/1.0`, `1.0` at `0.5`).
#[inline]
pub fn midpoint_peak_envelope(progress_01: f32, sharpness: f32) -> f32 {
    let t = progress_01.clamp(0.0, 1.0);
    let tri = 1.0 - (2.0 * t - 1.0).abs();
    let smooth = tri * tri * (3.0 - 2.0 * tri);
    smooth.powf(sharpness.clamp(0.25, 4.0))
}
