use bytemuck::{Pod, Zeroable};
use glam::Vec2;

use super::bindings::{Bindings, Slot};
use super::glyph_maker::{DRAW_BYTES, GlyphMaker};
use super::gpu::Gpu;
use super::growing_buffer::GrowingBuffer;
use super::mesh_pool::filled_buffer;
use super::pipelines::layout;
use super::shader_modules::{ShaderError, ShaderModules};
use super::targets::{GLYPH_DEPTH_FORMAT, PICTURE_FORMAT, Targets};
use crate::glyph::{CellSize, CharacterSet, GlyphAtlas, SizeImage};
use crate::scene::{Overlay, OverlayGlyph};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SizeInfo {
    cell: [f32; 2],
    tile: [f32; 2],
    margin: [f32; 2],
    tiles_per_row: u32,
    padding: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PlacedGlyph {
    position: [f32; 2],
    depth: f32,
    colour: u32,
    shape: u32,
    slope: u32,
}

const _: () =
    assert!(size_of::<PlacedGlyph>() as u64 == super::glyph_maker::PLACED_GLYPH_BYTES);

const ATLAS_LEVELS: u32 = 3;
/// Glyphs are drawn in batches that share one short list of corners.
const GLYPHS_IN_BATCH: u32 = 4096;
const CORNERS: u32 = 4;
const INDICES: u32 = 6;

/// What drawing needs to know about the characters.
struct Shared {
    info: GrowingBuffer,
    ink_boxes: GrowingBuffer,
    atlas: wgpu::TextureView,
}

/// Draws the frame's glyphs, then the text over them.
pub(crate) struct TextPass {
    pipeline: wgpu::RenderPipeline,
    /// The corners of one batch, two triangles to a glyph.
    indices: wgpu::Buffer,
    shared: Shared,
    world: Bindings,
    overlay_glyphs: GrowingBuffer,
    overlay: Bindings,
    overlay_count: u32,
}

impl TextPass {
    pub fn new(
        gpu: &Gpu,
        modules: &ShaderModules,
        frame: &wgpu::BindGroupLayout,
        glyphs: &GlyphMaker,
        atlas: &GlyphAtlas,
    ) -> Result<Self, ShaderError> {
        use wgpu::BufferUsages as Usage;
        let shared = Shared::new(gpu, atlas);
        let overlay_glyphs = GrowingBuffer::new(gpu, "overlay", Usage::STORAGE);
        let bind = |placed| bind(gpu, placed, &shared);
        let world = bind(&glyphs.placed);
        let overlay = bind(&overlay_glyphs.buffer);
        let pipeline_layout = layout(&gpu.device, &[frame, &world.layout]);
        Ok(Self {
            pipeline: pipeline(gpu, &pipeline_layout, &modules.text()?),
            indices: batch_indices(gpu),
            world,
            overlay,
            overlay_glyphs,
            overlay_count: 0,
            shared,
        })
    }

    pub fn write_overlay(
        &mut self,
        gpu: &Gpu,
        overlay: &Overlay,
        atlas: &GlyphAtlas,
        corner: Vec2,
    ) {
        let placed: Vec<PlacedGlyph> = overlay
            .glyphs()
            .iter()
            .filter_map(|glyph| place(glyph, atlas, corner))
            .collect();
        self.overlay_count = placed.len() as u32;
        if self.overlay_glyphs.write(gpu, &placed) {
            let placed = &self.overlay_glyphs.buffer;
            self.overlay = bind(gpu, placed, &self.shared);
        }
    }

    pub fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
        targets: &Targets,
        glyphs: &GlyphMaker,
    ) {
        let colour = wgpu::RenderPassColorAttachment {
            view: &targets.picture,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("text"),
            color_attachments: &[Some(colour)],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.glyph_depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(1, &self.world.group, &[]);
        pass.draw_indexed_indirect(&glyphs.text_draws, 0);
        pass.draw_indexed_indirect(&glyphs.text_draws, DRAW_BYTES);
        pass.set_bind_group(1, &self.overlay.group, &[]);
        let batches = self.overlay_count / GLYPHS_IN_BATCH;
        let drawn = batches * GLYPHS_IN_BATCH;
        let rest = (self.overlay_count - drawn) * INDICES;
        pass.draw_indexed(0..GLYPHS_IN_BATCH * INDICES, 0, 0..batches);
        pass.draw_indexed(0..rest, (drawn * CORNERS) as i32, 0..1);
    }
}

impl Shared {
    fn new(gpu: &Gpu, atlas: &GlyphAtlas) -> Self {
        use wgpu::BufferUsages as Usage;
        let mut info = GrowingBuffer::new(gpu, "glyph sizes", Usage::UNIFORM);
        info.write(gpu, &CellSize::ALL.map(|size| size_info(atlas, size)));
        let mut ink_boxes = GrowingBuffer::new(gpu, "ink boxes", Usage::STORAGE);
        ink_boxes.write(gpu, &all_ink_boxes(atlas));
        Self {
            info,
            ink_boxes,
            atlas: upload(gpu, atlas),
        }
    }
}

/// The boxes of every size, each in a block as long as the largest character set.
fn all_ink_boxes(atlas: &GlyphAtlas) -> Vec<[f32; 4]> {
    CellSize::ALL
        .iter()
        .flat_map(|&size| {
            let boxes = atlas.image(size).ink_boxes().iter().copied();
            boxes
                .chain(std::iter::repeat([0; 4]))
                .take(CharacterSet::MAX_LEN)
        })
        .map(|ink_box| ink_box.map(|side| side as f32))
        .collect()
}

fn bind(gpu: &Gpu, placed: &wgpu::Buffer, shared: &Shared) -> Bindings {
    Bindings::new(
        &gpu.device,
        "text",
        wgpu::ShaderStages::VERTEX_FRAGMENT,
        &[
            Slot::Storage(placed),
            Slot::Uniform(&shared.info.buffer),
            Slot::TextureArray(&shared.atlas),
            Slot::Storage(&shared.ink_boxes.buffer),
        ],
    )
}

fn pipeline(
    gpu: &Gpu,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    let brighter = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Max,
    };
    let target = wgpu::ColorTargetState {
        blend: Some(wgpu::BlendState {
            color: brighter,
            alpha: brighter,
        }),
        ..PICTURE_FORMAT.into()
    };
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("text"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vertex_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: GLYPH_DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fragment_main"),
                compilation_options: Default::default(),
                targets: &[Some(target)],
            }),
            multiview_mask: None,
            cache: None,
        })
}

fn batch_indices(gpu: &Gpu) -> wgpu::Buffer {
    let corners = (0..GLYPHS_IN_BATCH)
        .flat_map(|glyph| [0, 1, 2, 2, 1, 3].map(|corner| glyph * CORNERS + corner));
    let indices: Vec<u16> = corners.map(|corner| corner as u16).collect();
    filled_buffer(gpu, &indices, wgpu::BufferUsages::INDEX)
}

fn size_info(atlas: &GlyphAtlas, size: CellSize) -> SizeInfo {
    let image = atlas.image(size);
    let floats = |pair: [u32; 2]| pair.map(|side| side as f32);
    SizeInfo {
        cell: floats(size.pixels()),
        tile: floats(image.tile_texels()),
        margin: floats(image.margin_texels()),
        tiles_per_row: image.tiles_per_row(),
        padding: 0,
    }
}

/// `corner` is the screen's top left corner in the picture.
fn place(
    glyph: &OverlayGlyph,
    atlas: &GlyphAtlas,
    corner: Vec2,
) -> Option<PlacedGlyph> {
    let character = atlas.characters().index_of(glyph.character)?;
    let colour = glyph.style.colour * (1.0 + glyph.style.glow * GLOW_GAIN);
    Some(PlacedGlyph {
        position: (glyph.position + corner).to_array(),
        depth: 0.0,
        colour: pack_hdr(colour.to_array()),
        shape: character | (glyph.style.size.index() as u32) << 10,
        slope: 0,
    })
}

/// The same as in `shaders/emit.wgsl`.
const GLOW_GAIN: f32 = 2.5;

/// Three 9-bit channels that share a 5-bit exponent, as `pack_hdr` in WGSL.
fn pack_hdr(colour: [f32; 3]) -> u32 {
    let limited = colour.map(|channel| channel.clamp(0.0, 65408.0));
    let largest = limited.into_iter().fold(1e-9, f32::max);
    let exponent = largest.log2().floor().max(-16.0) + 16.0;
    let scale = (exponent - 24.0).exp2();
    let [red, green, blue] =
        limited.map(|channel| (channel / scale).round().min(511.0) as u32);
    red | green << 9 | blue << 18 | (exponent as u32) << 27
}

/// One array layer for each size. Smaller sizes leave part of theirs empty.
fn upload(gpu: &Gpu, atlas: &GlyphAtlas) -> wgpu::TextureView {
    let images = CellSize::ALL.map(|size| atlas.image(size));
    let largest = |side: fn(&SizeImage) -> u32| images.iter().map(|&i| side(i)).max();
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("glyph atlas"),
        size: wgpu::Extent3d {
            width: largest(SizeImage::width).unwrap_or(1),
            height: largest(SizeImage::height).unwrap_or(1),
            depth_or_array_layers: images.len() as u32,
        },
        mip_level_count: ATLAS_LEVELS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (layer, image) in (0..).zip(images) {
        (0..ATLAS_LEVELS).for_each(|level| {
            write_level(gpu, &texture, image, layer, level);
        });
    }
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

fn write_level(
    gpu: &Gpu,
    texture: &wgpu::Texture,
    image: &SizeImage,
    layer: u32,
    level: u32,
) {
    let Some(bytes) = image.level(level as usize) else {
        return;
    };
    let [width, height] = [image.width(), image.height()].map(|side| side >> level);
    gpu.queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: layer,
            },
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_colours_keep_their_value() {
        let packed = pack_hdr([1.0, 0.5, 4.0]);
        let scale = ((packed >> 27) as f32 - 24.0).exp2();
        let channel = |shift: u32| ((packed >> shift) & 511) as f32 * scale;
        assert_eq!([channel(0), channel(9), channel(18)], [1.0, 0.5, 4.0]);
    }
}
