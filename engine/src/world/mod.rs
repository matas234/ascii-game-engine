//! 3D worlds drawn as glyphs: models, the materials that put glyphs on their
//! surfaces, the grid that still surfaces are drawn on, and simulated cloth
//! and water. It all ends in a flat list of glyphs for the renderer.

pub mod area;
pub mod backdrop;
pub mod behaviour;
pub mod cloth;
pub mod heights;
pub mod kinds;
pub mod level;
pub mod material;
pub mod model;
pub mod occlusion;
pub mod paint;
pub mod scatter;
pub mod shading;
pub mod shapes;
pub mod skin;
pub mod stage;
pub mod water;
