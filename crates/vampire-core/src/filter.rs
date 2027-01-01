//! Fast separable filters, mip pyramids, gradients, and optical blur kernels.
//!
//! Designed so even huge blur/glow radii (200+ px) remain O(N) per pixel inside
//! EffectCraft's fuel-budgeted WASM runtime as well as on native CPU/GPU.

use crate::buffer::{BufferPool, EdgeMode, FrameBuffer, FrameSlice};

/// 3-pass separable sliding-window box blur approximating a Gaussian of radius `sigma_x / sigma_y`.
/// Runtime is strictly O(width * height) regardless of radius!
pub fn fast_gaussian_blur(
    src: FrameSlice<'_>,
    dst: &mut [[f32; 4]],
    sigma_x: f32,
    sigma_y: f32,
    passes: usize,
    edge: EdgeMode,
    pool: &mut BufferPool,
) {
    let w = src.width;
    let h = src.height;
    if w == 0 || h == 0 {
        return;
    }
    let len = w * h;
    dst[..len].copy_from_slice(&src.pixels[..len]);

    let sx = sigma_x.max(0.0);
    let sy = sigma_y.max(0.0);
    if sx < 0.05 && sy < 0.05 {
        return;
    }

    let n_passes = passes.clamp(1, 3);
    let rx = boxes_for_gauss(sx, n_passes);
    let ry = boxes_for_gauss(sy, n_passes);

    let mut tmp = pool.acquire(w, h);
    for p in 0..n_passes {
        let bx = rx[p];
        let by = ry[p];
        if bx > 0 {
            box_blur_h(dst, &mut tmp.pixels, w, h, bx, edge);
            if by > 0 {
                box_blur_v(&tmp.pixels, dst, w, h, by, edge);
            } else {
                dst[..len].copy_from_slice(&tmp.pixels[..len]);
            }
        } else if by > 0 {
            box_blur_v(dst, &mut tmp.pixels, w, h, by, edge);
            dst[..len].copy_from_slice(&tmp.pixels[..len]);
        }
    }

    // Subpixel interpolation when sigma is fractional < 1.5 for jitter-free animated ramps.
    let max_s = sx.max(sy);
    if max_s < 1.2 {
        let t = (max_s / 1.2).clamp(0.0, 1.0);
        for i in 0..len {
            for c in 0..4 {
                dst[i][c] = src.pixels[i][c] + (dst[i][c] - src.pixels[i][c]) * t;
            }
        }
    }
    pool.release(tmp);
}

fn boxes_for_gauss(sigma: f32, n: usize) -> [usize; 3] {
    if sigma < 0.35 {
        return [0, 0, 0];
    }
    let nf = n as f32;
    let w_ideal = ((12.0 * sigma * sigma / nf) + 1.0).sqrt();
    let mut wl = w_ideal.floor() as isize;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wl = wl.max(1);
    let wu = wl + 2;
    let m_ideal = (12.0 * sigma * sigma - nf * (wl * wl) as f32 - 4.0 * nf * wl as f32 - 3.0 * nf)
        / (-4.0 * wl as f32 - 4.0);
    let m = m_ideal.round() as isize;
    let mut out = [0usize; 3];
    for (i, slot) in out.iter_mut().take(n).enumerate() {
        let w_box = if (i as isize) < m { wl } else { wu };
        *slot = ((w_box - 1) / 2).max(0) as usize;
    }
    out
}

fn box_blur_h(
    src: &[[f32; 4]],
    dst: &mut [[f32; 4]],
    w: usize,
    h: usize,
    r: usize,
    edge: EdgeMode,
) {
    if r == 0 {
        dst[..w * h].copy_from_slice(&src[..w * h]);
        return;
    }
    let inv = 1.0 / (2 * r + 1) as f32;
    let ri = r as isize;
    let wi = w as isize;
    for y in 0..h {
        let row = &src[y * w..(y + 1) * w];
        let out_row = &mut dst[y * w..(y + 1) * w];
        let mut acc = [0.0f32; 4];
        for kx in -ri..=ri {
            let p = sample_row(row, kx, wi, edge);
            acc[0] += p[0];
            acc[1] += p[1];
            acc[2] += p[2];
            acc[3] += p[3];
        }
        out_row[0] = [acc[0] * inv, acc[1] * inv, acc[2] * inv, acc[3] * inv];
        for x in 1..w {
            let xi = x as isize;
            let add_p = sample_row(row, xi + ri, wi, edge);
            let sub_p = sample_row(row, xi - ri - 1, wi, edge);
            acc[0] += add_p[0] - sub_p[0];
            acc[1] += add_p[1] - sub_p[1];
            acc[2] += add_p[2] - sub_p[2];
            acc[3] += add_p[3] - sub_p[3];
            out_row[x] = [
                (acc[0] * inv).max(0.0),
                (acc[1] * inv).max(0.0),
                (acc[2] * inv).max(0.0),
                (acc[3] * inv).clamp(0.0, 1.0),
            ];
        }
    }
}

fn box_blur_v(
    src: &[[f32; 4]],
    dst: &mut [[f32; 4]],
    w: usize,
    h: usize,
    r: usize,
    edge: EdgeMode,
) {
    if r == 0 {
        dst[..w * h].copy_from_slice(&src[..w * h]);
        return;
    }
    let inv = 1.0 / (2 * r + 1) as f32;
    let ri = r as isize;
    let hi = h as isize;
    for x in 0..w {
        let mut acc = [0.0f32; 4];
        for ky in -ri..=ri {
            let p = sample_col(src, x, ky, w, hi, edge);
            acc[0] += p[0];
            acc[1] += p[1];
            acc[2] += p[2];
            acc[3] += p[3];
        }
        dst[x] = [acc[0] * inv, acc[1] * inv, acc[2] * inv, acc[3] * inv];
        for y in 1..h {
            let yi = y as isize;
            let add_p = sample_col(src, x, yi + ri, w, hi, edge);
            let sub_p = sample_col(src, x, yi - ri - 1, w, hi, edge);
            acc[0] += add_p[0] - sub_p[0];
            acc[1] += add_p[1] - sub_p[1];
            acc[2] += add_p[2] - sub_p[2];
            acc[3] += add_p[3] - sub_p[3];
            dst[y * w + x] = [
                (acc[0] * inv).max(0.0),
                (acc[1] * inv).max(0.0),
                (acc[2] * inv).max(0.0),
                (acc[3] * inv).clamp(0.0, 1.0),
            ];
        }
    }
}

#[inline]
fn sample_row(row: &[[f32; 4]], x: isize, wi: isize, edge: EdgeMode) -> [f32; 4] {
    let idx = match edge {
        EdgeMode::Clamp => x.clamp(0, wi - 1),
        EdgeMode::Transparent => {
            if x < 0 || x >= wi {
                return [0.0; 4];
            }
            x
        }
        EdgeMode::Repeat => x.rem_euclid(wi),
        EdgeMode::Mirror => {
            if wi <= 1 {
                0
            } else {
                let p = 2 * wi - 2;
                let m = x.rem_euclid(p);
                if m < wi { m } else { p - m }
            }
        }
    };
    row[idx as usize]
}

#[inline]
fn sample_col(
    src: &[[f32; 4]],
    x: usize,
    y: isize,
    w: usize,
    hi: isize,
    edge: EdgeMode,
) -> [f32; 4] {
    let idx = match edge {
        EdgeMode::Clamp => y.clamp(0, hi - 1),
        EdgeMode::Transparent => {
            if y < 0 || y >= hi {
                return [0.0; 4];
            }
            y
        }
        EdgeMode::Repeat => y.rem_euclid(hi),
        EdgeMode::Mirror => {
            if hi <= 1 {
                0
            } else {
                let p = 2 * hi - 2;
                let m = y.rem_euclid(p);
                if m < hi { m } else { p - m }
            }
        }
    };
    src[(idx as usize) * w + x]
}

/// Downsamples a linear/premultiplied buffer by 2x using 4-tap tent/box filter.
pub fn downsample_2x(src: FrameSlice<'_>, dst: &mut FrameBuffer) {
    let nw = (src.width / 2).max(1);
    let nh = (src.height / 2).max(1);
    dst.resize_zero(nw, nh);
    for y in 0..nh {
        let sy0 = (y * 2).min(src.height - 1);
        let sy1 = (sy0 + 1).min(src.height - 1);
        for x in 0..nw {
            let sx0 = (x * 2).min(src.width - 1);
            let sx1 = (sx0 + 1).min(src.width - 1);
            let a = src.pixels[sy0 * src.width + sx0];
            let b = src.pixels[sy0 * src.width + sx1];
            let c = src.pixels[sy1 * src.width + sx0];
            let d = src.pixels[sy1 * src.width + sx1];
            dst.pixels[y * nw + x] = [
                0.25 * (a[0] + b[0] + c[0] + d[0]),
                0.25 * (a[1] + b[1] + c[1] + d[1]),
                0.25 * (a[2] + b[2] + c[2] + d[2]),
                0.25 * (a[3] + b[3] + c[3] + d[3]),
            ];
        }
    }
}

/// Multi-octave optical glow pyramid (builds 4 cascaded downsampled blurs & sums them
/// weighted by `spread` and per-channel `width_rgb` falloff for creamy Hollywood glow).
pub fn multi_scale_glow_pyramid(
    src_energy: FrameSlice<'_>,
    radius_px: f32,
    aspect_xy: [f32; 2],
    spread: f32,
    width_rgb: [f32; 3],
    out_linear: &mut [[f32; 4]],
    pool: &mut BufferPool,
) {
    let w = src_energy.width;
    let h = src_energy.height;
    if w == 0 || h == 0 || radius_px <= 0.05 {
        for p in out_linear.iter_mut().take(w * h) {
            *p = [0.0; 4];
        }
        return;
    }

    // Build 4 pyramid levels (1x, 1/2x, 1/4x, 1/8x) for wide exponential halo falloff.
    let mut lvl0 = pool.acquire(w, h);
    let mut lvl1 = pool.acquire((w / 2).max(1), (h / 2).max(1));
    let mut lvl2 = pool.acquire((w / 4).max(1), (h / 4).max(1));
    let mut lvl3 = pool.acquire((w / 8).max(1), (h / 8).max(1));

    let base_rx = (radius_px * aspect_xy[0]).max(0.0);
    let base_ry = (radius_px * aspect_xy[1]).max(0.0);

    // Chromatic RGB channel dispersion: apply slight additional blur offset on R/G/B when width_rgb differs.
    fast_gaussian_blur(
        src_energy,
        &mut lvl0.pixels,
        (base_rx * 0.22).min(18.0),
        (base_ry * 0.22).min(18.0),
        2,
        EdgeMode::Transparent,
        pool,
    );

    downsample_2x(lvl0.as_view(), &mut lvl1);
    let mut lvl1_blur = pool.acquire(lvl1.width, lvl1.height);
    fast_gaussian_blur(
        lvl1.as_view(),
        &mut lvl1_blur.pixels,
        (base_rx * 0.28).max(1.0),
        (base_ry * 0.28).max(1.0),
        2,
        EdgeMode::Transparent,
        pool,
    );

    downsample_2x(lvl1_blur.as_view(), &mut lvl2);
    let mut lvl2_blur = pool.acquire(lvl2.width, lvl2.height);
    fast_gaussian_blur(
        lvl2.as_view(),
        &mut lvl2_blur.pixels,
        (base_rx * 0.32).max(1.2),
        (base_ry * 0.32).max(1.2),
        2,
        EdgeMode::Transparent,
        pool,
    );

    downsample_2x(lvl2_blur.as_view(), &mut lvl3);
    let mut lvl3_blur = pool.acquire(lvl3.width, lvl3.height);
    fast_gaussian_blur(
        lvl3.as_view(),
        &mut lvl3_blur.pixels,
        (base_rx * 0.38).max(1.5),
        (base_ry * 0.38).max(1.5),
        2,
        EdgeMode::Transparent,
        pool,
    );

    // Weights controlled by spread (0..2). Higher spread pushes energy into wider outer mip octaves.
    let s = spread.clamp(0.05, 2.5);
    let w0 = 0.48 / (1.0 + 0.35 * s);
    let w1 = 0.34 * s.powf(0.45);
    let w2 = 0.24 * s.powf(0.75);
    let w3 = 0.18 * s.powf(1.05);
    let norm = 1.0 / (w0 + w1 + w2 + w3).max(1e-4);

    let v1 = lvl1_blur.as_view();
    let v2 = lvl2_blur.as_view();
    let v3 = lvl3_blur.as_view();

    let denom_w = (w.saturating_sub(1)).max(1) as f32;
    let denom_h = (h.saturating_sub(1)).max(1) as f32;

    // Sample RGB channels with subtle chromatic mip-bias if width_rgb != [1,1,1]
    for y in 0..h {
        let ny = y as f32 / denom_h;
        for x in 0..w {
            let nx = x as f32 / denom_w;
            let p0 = lvl0.pixels[y * w + x];
            let p1 = v1.sample_uv(nx, ny, EdgeMode::Transparent);
            let p2 = v2.sample_uv(nx, ny, EdgeMode::Transparent);
            let p3 = v3.sample_uv(nx, ny, EdgeMode::Transparent);

            let mut out = [0.0f32; 4];
            for ch in 0..3 {
                let c_scale = width_rgb[ch].clamp(0.25, 2.5);
                // Larger width_rgb pushes that channel further toward outer mip layers.
                let cw0 = w0 / c_scale.sqrt();
                let cw1 = w1 * c_scale.powf(0.35);
                let cw2 = w2 * c_scale.powf(0.70);
                let cw3 = w3 * c_scale.powf(1.0);
                out[ch] = (p0[ch] * cw0 + p1[ch] * cw1 + p2[ch] * cw2 + p3[ch] * cw3) * norm;
            }
            out[3] = (p0[3] * w0 + p1[3] * w1 + p2[3] * w2 + p3[3] * w3) * norm;
            out_linear[y * w + x] = out;
        }
    }

    pool.release(lvl0);
    pool.release(lvl1);
    pool.release(lvl1_blur);
    pool.release(lvl2);
    pool.release(lvl2_blur);
    pool.release(lvl3);
    pool.release(lvl3_blur);
}

/// Computes Sobel horizontal and vertical luminance gradients `[gx, gy, magnitude]`.
#[inline]
pub fn sobel_grad(src: FrameSlice<'_>, x: isize, y: isize, edge: EdgeMode) -> [f32; 3] {
    let tl = src.sample_luma(x - 1, y - 1, edge);
    let tc = src.sample_luma(x, y - 1, edge);
    let tr = src.sample_luma(x + 1, y - 1, edge);
    let ml = src.sample_luma(x - 1, y, edge);
    let mr = src.sample_luma(x + 1, y, edge);
    let bl = src.sample_luma(x - 1, y + 1, edge);
    let bc = src.sample_luma(x, y + 1, edge);
    let br = src.sample_luma(x + 1, y + 1, edge);

    let gx = -tl + tr - 2.0 * ml + 2.0 * mr - bl + br;
    let gy = -tl - 2.0 * tc - tr + bl + 2.0 * bc + br;
    let mag = (gx * gx + gy * gy).sqrt();
    [gx, gy, mag]
}

/// Fast exponential decay approximation `exp(-x)` for `x >= 0` (avoids slow WASM libm exp).
#[inline]
pub fn fast_exp_neg(x: f32) -> f32 {
    if x <= 0.0 {
        return 1.0;
    }
    if x > 14.0 {
        return 0.0;
    }
    let d = 1.0 + x + 0.48 * x * x + 0.235 * x * x * x;
    1.0 / d
}

/// Signed-distance-style normalized radius inside a regular `sides`-gon aperture iris.
/// Returns `<= 1.0` inside the polygon; `roundness` in `0..1` blends to a circle.
#[inline]
pub fn polygon_iris_factor(dx: f32, dy: f32, sides: usize, roundness: f32, rot_rad: f32) -> f32 {
    let r = (dx * dx + dy * dy).sqrt();
    if r <= 1e-6 || sides < 3 || roundness >= 0.99 {
        return r;
    }
    let sector = std::f32::consts::TAU / sides as f32;
    let half = 0.5 * sector;
    let ang = (dy.atan2(dx) - rot_rad).rem_euclid(sector) - half;
    let poly_scale = half.cos() / ang.cos().max(0.1);
    let mixed = poly_scale + (1.0 - poly_scale) * roundness.clamp(0.0, 1.0);
    r / mixed
}

/// Oriented directional line blur (centered bidirectional sampling with Gaussian/tent weights).
pub fn directional_blur_pass(
    src: FrameSlice<'_>,
    dst: &mut [[f32; 4]],
    angle_rad: f32,
    length_px: f32,
    taps: usize,
    edge: EdgeMode,
) {
    let w = src.width;
    let h = src.height;
    let len = w * h;
    if length_px <= 0.1 || taps <= 1 {
        dst[..len].copy_from_slice(&src.pixels[..len]);
        return;
    }
    let (s, c) = angle_rad.sin_cos();
    let half_taps = (taps / 2).max(1) as isize;
    let step = length_px / half_taps as f32;
    let inv_sigma2 = 1.0 / (0.5 * (half_taps as f32).max(1.0)).powi(2);

    for y in 0..h {
        let fy = y as f32;
        for x in 0..w {
            let fx = x as f32;
            let mut acc = [0.0f32; 4];
            let mut w_sum = 0.0f32;
            for k in -half_taps..=half_taps {
                let kf = k as f32;
                let weight = fast_exp_neg(0.5 * kf * kf * inv_sigma2);
                let px = fx + c * kf * step;
                let py = fy + s * kf * step;
                let sample = src.sample_bilinear(px, py, edge);
                acc[0] += sample[0] * weight;
                acc[1] += sample[1] * weight;
                acc[2] += sample[2] * weight;
                acc[3] += sample[3] * weight;
                w_sum += weight;
            }
            let inv = 1.0 / w_sum.max(1e-5);
            dst[y * w + x] = [acc[0] * inv, acc[1] * inv, acc[2] * inv, acc[3] * inv];
        }
    }
}

/// Polygonal/disk convolution blur with optional specular highlight boost (`Bokeh` / `Defocus` / `LensBlur`).
pub fn bokeh_iris_blur(
    src: FrameSlice<'_>,
    dst: &mut [[f32; 4]],
    radius_px: f32,
    blades: usize,
    roundness: f32,
    rot_rad: f32,
    ring_samples: usize,
    highlight_thresh: f32,
    highlight_boost: f32,
    edge: EdgeMode,
) {
    let w = src.width;
    let h = src.height;
    let len = w * h;
    if radius_px <= 0.15 {
        dst[..len].copy_from_slice(&src.pixels[..len]);
        return;
    }

    // Generate Fibonacci-spiral offsets shaped into an `N`-blade polygonal iris!
    let total = ring_samples.clamp(12, 48);
    let golden_angle = 2.399_963_2f32;
    let mut offsets: Vec<[f32; 2]> = Vec::with_capacity(total);
    for i in 0..total {
        let frac = (i as f32 + 0.5) / total as f32;
        let r = frac.sqrt();
        let theta = i as f32 * golden_angle;
        let dx = theta.cos();
        let dy = theta.sin();
        // Scale radial boundary cleanly by regular polygon radius
        let poly_r = if blades >= 3 && roundness < 0.99 {
            let sector = std::f32::consts::TAU / blades as f32;
            let half = 0.5 * sector;
            let a = (theta - rot_rad).rem_euclid(sector) - half;
            let p = half.cos() / a.cos().max(0.15);
            p + (1.0 - p) * roundness.clamp(0.0, 1.0)
        } else {
            1.0
        };
        offsets.push([dx * r * poly_r * radius_px, dy * r * poly_r * radius_px]);
    }

    for y in 0..h {
        let fy = y as f32;
        for x in 0..w {
            let fx = x as f32;
            let mut acc = [0.0f32; 4];
            let mut w_sum = 0.0f32;
            for &[ox, oy] in &offsets {
                let p = src.sample_bilinear(fx + ox, fy + oy, edge);
                let luma_val = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
                let excess = (luma_val - highlight_thresh).max(0.0);
                let weight = 1.0 + excess * highlight_boost * 4.0;
                acc[0] += p[0] * weight;
                acc[1] += p[1] * weight;
                acc[2] += p[2] * weight;
                acc[3] += p[3] * weight;
                w_sum += weight;
            }
            let inv = 1.0 / w_sum.max(1e-5);
            dst[y * w + x] = [acc[0] * inv, acc[1] * inv, acc[2] * inv, (acc[3] * inv).clamp(0.0, 1.0)];
        }
    }
}
