use bytemuck::{Pod, Zeroable};

use super::bindings::{Bindings, Slot};
use super::glyph_maker::{DRAW_BYTES, GlyphMaker};
use super::gpu::Gpu;
use super::growing_buffer::GrowingBuffer;
use super::halo_pass::HaloPass;
use super::page::Placement;
use super::pipelines::layout;
use super::shader_modules::{ShaderError, ShaderModules};
use super::targets::{GLYPH_DEPTH_FORMAT, PICTURE_FORMAT, Targets};
use super::ui_layers::{MadeGlyphs, PlacedPanels, UiLayers};
use crate::glyph::{CellSize, CharacterSet, GlyphAtlas, SizeImage};
use crate::ui::UiState;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SizeInfo {
    cell: [f32; 2],
    tile: [f32; 2],
    margin: [f32; 2],
    tiles_per_row: u32,
    padding: u32,
}

const ATLAS_LEVELS: u32 = 3;
/// Glyphs are drawn in batches that share one short list of corners.
pub(super) const GLYPHS_IN_BATCH: u32 = 4096;
pub(super) const CORNERS: u32 = 4;
pub(super) const INDICES: u32 = 6;

/// What drawing needs to know about the characters.
pub(super) struct Shared {
    info: GrowingBuffer,
    ink_boxes: GrowingBuffer,
    atlas: wgpu::TextureView,
}

/// Draws the world's glyphs, then the panels over them.
pub(crate) struct TextPass {
    pipeline: wgpu::RenderPipeline,
    /// Puts solid glyphs into the depth, so they hide what is behind them.
    solid: wgpu::RenderPipeline,
    /// The corners of one batch, two triangles to a glyph.
    indices: wgpu::Buffer,
    shared: Shared,
    /// Where the world is in the picture.
    placement: GrowingBuffer,
    world: Bindings,
    ui: UiLayers,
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
        let placement = GrowingBuffer::new(gpu, "text placement", Usage::UNIFORM);
        let world = bind(gpu, &glyphs.placed, &placement, &shared);
        let pipeline_layout = layout(&gpu.device, &[frame, &world.layout]);
        let module = modules.text()?;
        Ok(Self {
            pipeline: pipeline(gpu, &pipeline_layout, &module, Step::Ink),
            solid: pipeline(gpu, &pipeline_layout, &module, Step::Depth),
            indices: batch_indices(gpu),
            placement,
            world,
            ui: UiLayers::new(gpu, modules, frame, &shared)?,
            shared,
        })
    }

    pub fn place(&mut self, gpu: &Gpu, placement: Placement) {
        self.placement.write(gpu, &[placement]);
    }

    pub fn write_panels(
        &mut self,
        gpu: &Gpu,
        ui: &UiState,
        atlas: &GlyphAtlas,
        panels: PlacedPanels,
    ) {
        self.ui.write(gpu, ui, atlas, &self.shared, panels);
    }

    pub fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
        targets: &Targets,
        glyphs: &GlyphMaker,
        halo: &HaloPass,
        ui: &UiState,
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
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(1, &self.world.group, &[]);
        for pipeline in [&self.solid, &self.pipeline] {
            pass.set_pipeline(pipeline);
            pass.draw_indexed_indirect(&glyphs.text_draws, 0);
            pass.draw_indexed_indirect(&glyphs.text_draws, DRAW_BYTES);
        }
        let made = MadeGlyphs {
            pipeline: &self.pipeline,
            draws: &glyphs.text_draws,
            halo,
        };
        self.ui.draw(&mut pass, ui.picture(), made, targets.size);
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

pub(super) fn bind(
    gpu: &Gpu,
    placed: &wgpu::Buffer,
    placement: &GrowingBuffer,
    shared: &Shared,
) -> Bindings {
    Bindings::new(
        &gpu.device,
        "text",
        wgpu::ShaderStages::VERTEX_FRAGMENT,
        &[
            Slot::Storage(placed),
            Slot::Uniform(&shared.info.buffer),
            Slot::TextureArray(&shared.atlas),
            Slot::Storage(&shared.ink_boxes.buffer),
            Slot::Uniform(&placement.buffer),
        ],
    )
}

/// The two times that glyphs are drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Solid ones alone, without colour.
    Depth,
    Ink,
}

fn pipeline(
    gpu: &Gpu,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    step: Step,
) -> wgpu::RenderPipeline {
    let (vertex, fragment, write_mask) = match step {
        Step::Depth => (
            "solid_vertex_main",
            "solid_main",
            wgpu::ColorWrites::empty(),
        ),
        Step::Ink => ("vertex_main", "fragment_main", wgpu::ColorWrites::ALL),
    };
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
        write_mask,
        ..PICTURE_FORMAT.into()
    };
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("text"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(vertex),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: GLYPH_DEPTH_FORMAT,
                depth_write_enabled: Some(step == Step::Depth),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(fragment),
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
    let mut buffer = GrowingBuffer::new(gpu, "corners", wgpu::BufferUsages::INDEX);
    buffer.write(gpu, &indices);
    buffer.buffer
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
