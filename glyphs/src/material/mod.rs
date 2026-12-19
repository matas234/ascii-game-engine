//! Materials: typed settings in Rust, and WGSL that turns a surface into glyphs.

mod literals;
mod look;
mod materials;
mod settings;
mod shader;

pub(crate) use literals::replace_literals;
pub use literals::{LiteralError, LiteralFault};
pub use look::{Layout, Look, Outline};
pub(crate) use materials::{Kind, MaterialIndex};
pub use materials::{Material, MaterialId, Materials};
pub use settings::{Field, Settings};
#[doc(hidden)]
pub use settings::{FieldInfo, settings_wgsl};
pub use shader::GlyphShader;
