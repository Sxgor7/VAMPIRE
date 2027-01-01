//! Frame buffer storage, reusable buffer pooling, edge wrapping, and subpixel samplers.

use crate::color::unpremul;

/// Edge sampling policy for warps, blurs, and convolutions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum EdgeMode {
    Clamp = 0,
    Transparent = 1,
    Mirror = 2,
    Repeat = 3,
}

impl EdgeMode {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            0 => Self::Clamp,
            1 => Self::Transparent,
            2 => Self::Mirror,
            3 => Self::Repeat,
            _ => Self::Clamp,
        }
    }
}

/// Owned premultiplied RGBA `f32` frame buffer.
#[derive(Debug, Clone)]
pub struct FrameBuffer {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[f32; 4]>,
}

impl FrameBuffer {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![[0.0; 4]; width.saturating_mul(height)],
        }
    }

    pub fn from_slice(width: usize, height: usize, slice: &[[f32; 4]]) -> Self {
        Self {
            width,
            height,
            pixels: slice[..width.saturating_mul(height)].to_vec(),
        }
    }

    pub fn resize_zero(&mut self, width: usize, height: usize) {
        self.width = width;
        self.height = height;
        let len = width.saturating_mul(height);
        self.pixels.clear();
        self.pixels.resize(len, [0.0; 4]);
    }

    #[inline]
    pub fn as_view(&self) -> FrameSlice<'_> {
        FrameSlice {
            width: self.width,
            height: self.height,
            pixels: &self.pixels,
        }
    }
}

/// Zero-copy read-only view over premultiplied RGBA `f32` pixels.
#[derive(Clone, Copy)]
pub struct FrameSlice<'a> {
    pub width: usize,
    pub height: usize,
    pub pixels: &'a [[f32; 4]],
}

impl<'a> FrameSlice<'a> {
    #[inline]
    pub fn new(width: usize, height: usize, pixels: &'a [[f32; 4]]) -> Self {
        Self {
            width,
            height,
            pixels,
        }
    }

    #[inline]
    pub fn get_pixel(&self, x: isize, y: isize, edge: EdgeMode) -> [f32; 4] {
        if self.width == 0 || self.height == 0 {
            return [0.0; 4];
        }
        let w = self.width as isize;
        let h = self.height as isize;
        let (sx, sy) = match edge {
            EdgeMode::Clamp => (x.clamp(0, w - 1), y.clamp(0, h - 1)),
            EdgeMode::Transparent => {
                if x < 0 || y < 0 || x >= w || y >= h {
                    return [0.0; 4];
                }
                (x, y)
            }
            EdgeMode::Repeat => (x.rem_euclid(w), y.rem_euclid(h)),
            EdgeMode::Mirror => (mirror_coord(x, w), mirror_coord(y, h)),
        };
        self.pixels[(sy as usize) * self.width + (sx as usize)]
    }

    /// Bilinear sampler in pixel coordinates (pixel centers at `x + 0.5`, or texel centers `0..w-1`).
    /// Uses texel-index coordinates `0..width-1`, matching `EffectCraft` point coordinates cleanly.
    #[inline]
    pub fn sample_bilinear(&self, fx: f32, fy: f32, edge: EdgeMode) -> [f32; 4] {
        if self.width == 0 || self.height == 0 {
            return [0.0; 4];
        }
        let x0 = fx.floor() as isize;
        let y0 = fy.floor() as isize;
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;

        let p00 = self.get_pixel(x0, y0, edge);
        let p10 = self.get_pixel(x0 + 1, y0, edge);
        let p01 = self.get_pixel(x0, y0 + 1, edge);
        let p11 = self.get_pixel(x0 + 1, y0 + 1, edge);

        let w00 = (1.0 - tx) * (1.0 - ty);
        let w10 = tx * (1.0 - ty);
        let w01 = (1.0 - tx) * ty;
        let w11 = tx * ty;

        [
            p00[0] * w00 + p10[0] * w10 + p01[0] * w01 + p11[0] * w11,
            p00[1] * w00 + p10[1] * w10 + p01[1] * w01 + p11[1] * w11,
            p00[2] * w00 + p10[2] * w10 + p01[2] * w01 + p11[2] * w11,
            p00[3] * w00 + p10[3] * w10 + p01[3] * w01 + p11[3] * w11,
        ]
    }

    /// Catmull-Rom bicubic interpolation for crisp optical lens warps and zooms.
    pub fn sample_bicubic(&self, fx: f32, fy: f32, edge: EdgeMode) -> [f32; 4] {
        if self.width == 0 || self.height == 0 {
            return [0.0; 4];
        }
        let ix = fx.floor() as isize;
        let iy = fy.floor() as isize;
        let tx = fx - ix as f32;
        let ty = fy - iy as f32;
        let wx = catmull_weights(tx);
        let wy = catmull_weights(ty);

        let mut acc = [0.0f32; 4];
        for j in 0..4 {
            let py = iy + (j as isize - 1);
            let mut row = [0.0f32; 4];
            for i in 0..4 {
                let p = self.get_pixel(ix + (i as isize - 1), py, edge);
                let w = wx[i];
                row[0] += p[0] * w;
                row[1] += p[1] * w;
                row[2] += p[2] * w;
                row[3] += p[3] * w;
            }
            let w = wy[j];
            acc[0] += row[0] * w;
            acc[1] += row[1] * w;
            acc[2] += row[2] * w;
            acc[3] += row[3] * w;
        }
        [
            acc[0].max(0.0),
            acc[1].max(0.0),
            acc[2].max(0.0),
            acc[3].clamp(0.0, 1.0),
        ]
    }

    /// Samples normalized `[0..1]` UV coordinates via bilinear interpolation.
    #[inline]
    pub fn sample_uv(&self, u: f32, v: f32, edge: EdgeMode) -> [f32; 4] {
        let fx = u * (self.width.saturating_sub(1)) as f32;
        let fy = v * (self.height.saturating_sub(1)) as f32;
        self.sample_bilinear(fx, fy, edge)
    }

    /// Samples straight luminance at integer coordinate.
    #[inline]
    pub fn sample_luma(&self, x: isize, y: isize, edge: EdgeMode) -> f32 {
        let (rgb, _) = unpremul(self.get_pixel(x, y, edge));
        crate::color::luma(rgb)
    }
}

#[inline]
fn mirror_coord(v: isize, n: isize) -> isize {
    if n <= 1 {
        return 0;
    }
    let period = 2 * n - 2;
    let m = v.rem_euclid(period);
    if m < n {
        m
    } else {
        period - m
    }
}

#[inline]
fn catmull_weights(t: f32) -> [f32; 4] {
    let t2 = t * t;
    let t3 = t2 * t;
    [
        -0.5 * t + t2 - 0.5 * t3,
        1.0 - 2.5 * t2 + 1.5 * t3,
        0.5 * t + 2.0 * t2 - 1.5 * t3,
        -0.5 * t2 + 0.5 * t3,
    ]
}

/// Reusable pool of scratch `FrameBuffer`s to avoid reallocations across passes/effects.
#[derive(Default)]
pub struct BufferPool {
    buffers: Vec<FrameBuffer>,
}

impl BufferPool {
    pub fn new() -> Self {
        Self {
            buffers: Vec::new(),
        }
    }

    pub fn acquire(&mut self, width: usize, height: usize) -> FrameBuffer {
        if let Some(mut b) = self.buffers.pop() {
            b.resize_zero(width, height);
            b
        } else {
            FrameBuffer::new(width, height)
        }
    }

    pub fn acquire_copy(&mut self, width: usize, height: usize, src: &[[f32; 4]]) -> FrameBuffer {
        let mut b = self.acquire(width, height);
        let len = width.saturating_mul(height).min(src.len());
        b.pixels[..len].copy_from_slice(&src[..len]);
        b
    }

    pub fn release(&mut self, buf: FrameBuffer) {
        if self.buffers.len() < 12 {
            self.buffers.push(buf);
        }
    }
}
