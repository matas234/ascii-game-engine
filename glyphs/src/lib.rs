//! Draws Bevy worlds as text. See `docs/DESIGN.md`.

// Lets the derive macro name this crate `::glyphs` inside the crate itself.
extern crate self as glyphs;

pub mod glyph;
pub mod material;
pub mod model;
pub mod offscreen;

pub mod picture;
mod plugin;
pub mod prelude;
mod render;
pub mod scene;

pub use glyphs_derive::Settings;
pub use image;
pub use plugin::{
    GlyphGpu, GlyphMaterial, GlyphModel, GlyphPlugin, PartError, PreviousCamera,
    Undrawable,
};
pub use render::{GlyphCounts, GpuError, RenderError, ShaderError};
