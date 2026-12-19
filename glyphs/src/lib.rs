//! Draws Bevy worlds as text. See `docs/DESIGN.md`.

// Lets the derive macro name this crate `::glyphs` inside the crate itself.
extern crate self as glyphs;

mod blender;
pub mod glyph;
pub mod level;
pub mod material;
pub mod model;
pub mod offscreen;

pub mod picture;
mod plugin;
pub mod prelude;
mod render;
pub mod scene;

pub use blender::BlendError;
pub use glyphs_derive::Settings;
pub use image;
pub use plugin::{
    GlyphApp, GlyphGpu, GlyphMaterial, GlyphModel, GlyphPlugin, GlyphSystems,
    JointError, Joints, PartError, PreviousCamera, ShownView, Undrawable,
    material_name,
};
pub use render::{GlyphCounts, GpuError, RenderError, ShaderError};
