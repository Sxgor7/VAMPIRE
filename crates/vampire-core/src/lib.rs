//! Core rendering primitives for Project VAMPIRE.
//!
//! Operates deterministically on premultiplied RGBA `f32` pixels (including HDR values > 1.0)
//! with zero external runtime imports so the exact same algorithms execute inside EffectCraft's
//! WebAssembly sandbox, native CPU helpers, and standalone tests.

pub mod buffer;
pub mod color;
pub mod filter;
pub mod noise;

pub use buffer::{BufferPool, EdgeMode, FrameBuffer, FrameSlice};
pub use color::{AlphaMode, BlendMode, ColorSpace};

/// Rendering context supplied to every VAMPIRE effect invocation.
#[derive(Debug, Clone, Copy)]
pub struct FrameCtx {
    pub width: usize,
    pub height: usize,
    /// Layer time in seconds.
    pub time: f64,
    /// Buffer pixels per layer pixel (e.g., 1.0 at Full resolution, 0.5 at Half).
    pub scale: f32,
    /// Optional neighboring frames (ABI 2 / temporal API 2).
    pub has_prev: bool,
    pub prev_time: f64,
    pub has_next: bool,
    pub next_time: f64,
}

impl FrameCtx {
    pub fn new(width: usize, height: usize, time: f64, scale: f64) -> Self {
        let safe_scale = if scale.is_finite() && scale > 0.01 {
            scale as f32
        } else {
            1.0
        };
        Self {
            width,
            height,
            time,
            scale: safe_scale,
            has_prev: false,
            prev_time: 0.0,
            has_next: false,
            next_time: 0.0,
        }
    }

    /// Scales a full-resolution pixel distance into current buffer pixels.
    #[inline]
    pub fn px(&self, full_res_pixels: f32) -> f32 {
        full_res_pixels * self.scale
    }

    /// Normalized aspect ratio (width / height), guarded against zero height.
    #[inline]
    pub fn aspect(&self) -> f32 {
        if self.height == 0 {
            1.0
        } else {
            self.width as f32 / self.height as f32
        }
    }
}
