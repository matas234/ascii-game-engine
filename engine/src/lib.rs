//! A game engine that draws 3D worlds as text. See `docs/DESIGN.md`.

// Lets the derive macro name this crate `::engine` inside the crate itself.
extern crate self as engine;

pub mod app;
pub mod asset;
mod game;
pub mod glyph;
mod loading;
pub mod material;
pub mod offscreen;
pub mod prelude;
mod render;
pub mod scene;
pub mod ui;

pub use engine_derive::Settings;
pub use game::{Game, run};
pub use glam;
pub use image;
pub use loading::Loading;
pub use render::{GlyphCounts, GpuError, RenderError, ShaderError};
