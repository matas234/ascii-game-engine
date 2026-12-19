//! Materials: typed settings in Rust, and WGSL that turns a surface into glyphs.

mod settings;

pub use settings::{Field, Settings};
#[doc(hidden)]
pub use settings::{FieldInfo, settings_wgsl};
