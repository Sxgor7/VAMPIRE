//! VAMPIRE Original Visual Effects Library across 6 Categories (A–F).

pub mod blur;
pub mod cinematic;
pub mod distort;
pub mod light;
pub mod stylize;
pub mod transition;

use vampire_core::{BufferPool, FrameCtx, FrameSlice};
use vampire_params::EffectManifest;

/// Execution context passed to every VAMPIRE effect render call.
pub struct EffectRenderCtx<'a> {
    pub frame: FrameCtx,
    pub prev: Option<FrameSlice<'a>>,
    pub next: Option<FrameSlice<'a>>,
    pub secondary: Option<FrameSlice<'a>>,
    pub pool: &'a mut BufferPool,
}

/// Unified interface implemented by every VAMPIRE effect.
pub trait VampireEffect: Send + Sync {
    fn manifest(&self) -> &'static EffectManifest;
    fn render(
        &self,
        ctx: &mut EffectRenderCtx<'_>,
        params: &[f64],
        pixels: &mut [[f32; 4]],
    ) -> Result<(), i32>;
}

pub const BLEND_MODE_OPTIONS: &[&str] = &[
    "Normal",
    "Screen",
    "Add",
    "Multiply",
    "Lighten",
    "Soft Light",
    "Overlay",
    "Color Dodge",
];

pub const EDGE_MODE_OPTIONS: &[&str] = &["Clamp", "Transparent", "Mirror", "Repeat"];

/// Returns every implemented VAMPIRE effect across all 6 categories.
pub fn all_effects() -> Vec<Box<dyn VampireEffect>> {
    let mut list: Vec<Box<dyn VampireEffect>> = Vec::new();
    light::register(&mut list);
    blur::register(&mut list);
    distort::register(&mut list);
    stylize::register(&mut list);
    cinematic::register(&mut list);
    transition::register(&mut list);
    list
}

/// Looks up an effect by stable plugin ID (`com.vampire.vfx.*`) or display name.
pub fn find_effect(id_or_name: &str) -> Option<Box<dyn VampireEffect>> {
    all_effects()
        .into_iter()
        .find(|fx| fx.manifest().id == id_or_name || fx.manifest().name == id_or_name)
}
