//! Draws a moment: a hidden 3D render, then the glyphs made from it. See
//! `docs/DESIGN.md` for the passes and why they are in this order.

mod bindings;
mod bloom_pass;
mod burst_pass;
mod field_pass;
mod frame_buffers;
mod frame_layout;
mod frame_scene;
mod geometry_pass;
mod glyph_grid;
mod glyph_maker;
mod gpu;
mod gpu_timer;
mod growing_buffer;
mod halo_pass;
mod kinds;
mod mesh_pool;
mod moment;
mod pipelines;
mod pooled_buffer;
mod readback;
mod renderer;
mod shader_modules;
mod shader_watch;
mod shadow;
mod shadow_pass;
mod swarm_pass;
mod targets;
mod text_pass;
mod texture_pool;
mod ui_layers;

pub(crate) use glyph_grid::{GlyphGrid, GridView};
pub use glyph_maker::GlyphCounts;
pub(crate) use gpu::Gpu;
pub use gpu::GpuError;
pub(crate) use moment::{
    Moment, PartShape, PlacedLight, PlacedPart, PortraitParts, Skin, SkinIndex,
    ThingPart,
};
pub(crate) use readback::read;
pub use renderer::RenderError;
pub(crate) use renderer::{PreparedFrame, Renderer};
pub use shader_modules::ShaderError;
