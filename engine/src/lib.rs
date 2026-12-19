//! A game engine that draws 3D worlds as text. See `docs/DESIGN.md`.

// Lets the derive macro name this crate `::engine` inside the crate itself.
extern crate self as engine;

pub mod app;
pub mod asset;
pub mod glyph;
pub mod material;
pub mod scene;

pub use engine_derive::Settings;
pub use glam;
