use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::{IVec2, UVec2, ivec2};

use super::bindings::{Bindings, Slot};
use super::geometry_pass::set_scissor;
use super::glyph_maker::DRAW_BYTES;
use super::gpu::Gpu;
use super::growing_buffer::GrowingBuffer;
use super::halo_pass::{self, HaloPass};
use super::page::{Page, Placement};
use super::pipelines::layout;
use super::shader_modules::{ShaderError, ShaderModules};
use super::targets::{GLYPH_DEPTH_FORMAT, PICTURE_FORMAT};
use super::text_pass::{self, CORNERS, GLYPHS_IN_BATCH, INDICES, Shared};
use crate::glyph::GlyphAtlas;
use crate::ui::{PlacedPortrait, Rect, Shade, Step, UiGlyph, UiPicture, UiState};

/// A glyph as `shaders/text.wgsl` reads it.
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

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ShadeRecord {
    low: [f32; 2],
    high: [f32; 2],
    light: f32,
    padding: f32,
}

/// Draws panels over the world. Their glyphs stay on the graphics card until they
/// change, also while the camera moves.
pub(super) struct UiLayers {
    shade: wgpu::RenderPipeline,
    glyphs: GrowingBuffer,
    shades: GrowingBuffer,
    /// Where the screen is in the picture.
    placement: GrowingBuffer,
    corner: IVec2,
    glyph_bindings: Bindings,
    shade_bindings: Bindings,
    portraits: Vec<PortraitBindings>,
    /// The revision of the panels that the buffers hold.
    revision: u64,
}

/// For drawing one portrait from where the page has it.
struct PortraitBindings {
    glyphs: Bindings,
    depth: Bindings,
}

/// What panels need to know about a frame.
pub(super) struct PlacedPanels<'a> {
    /// The screen's top left corner in the picture.
    pub corner: IVec2,
    pub picture_size: [u32; 2],
    pub page: &'a Page,
    /// Where the page has each portrait.
    pub places: &'a [Rect],
    /// The glyphs that the graphics card made.
    pub made: &'a wgpu::Buffer,
}

impl PlacedPanels<'_> {
    /// Panels show everything at its usual size.
    fn placement(&self, on_page: IVec2, on_screen: IVec2) -> Placement {
        Placement {
            on_page: on_page.as_vec2(),
            in_picture: (self.corner + on_screen).as_vec2(),
            picture_size: UVec2::from(self.picture_size).as_vec2(),
            magnification: 1.0,
            padding: 0.0,
        }
    }

    fn bind_portrait(
        &self,
        gpu: &Gpu,
        shared: &Shared,
        (place, portrait): (&Rect, &PlacedPortrait),
    ) -> PortraitBindings {
        let usage = wgpu::BufferUsages::UNIFORM;
        let mut placement = GrowingBuffer::new(gpu, "portrait placement", usage);
        placement.write(gpu, &[self.placement(place.low, portrait.area.low)]);
        PortraitBindings {
            glyphs: text_pass::bind(gpu, self.made, &placement, shared),
            depth: halo_pass::bind(gpu, self.page, &placement),
        }
    }
}

impl UiLayers {
    pub fn new(
        gpu: &Gpu,
        modules: &ShaderModules,
        frame: &wgpu::BindGroupLayout,
        shared: &Shared,
    ) -> Result<Self, ShaderError> {
        use wgpu::BufferUsages as Usage;
        let glyphs = GrowingBuffer::new(gpu, "panel glyphs", Usage::STORAGE);
        let shades = GrowingBuffer::new(gpu, "shades", Usage::STORAGE);
        let placement = GrowingBuffer::new(gpu, "panel placement", Usage::UNIFORM);
        let shade_bindings = bind_shades(gpu, &shades, &placement);
        let layout = layout(&gpu.device, &[frame, &shade_bindings.layout]);
        Ok(Self {
            shade: shade_pipeline(gpu, &layout, &modules.shade()?),
            glyph_bindings: text_pass::bind(gpu, &glyphs.buffer, &placement, shared),
            shade_bindings,
            portraits: Vec::new(),
            glyphs,
            shades,
            placement,
            corner: IVec2::ZERO,
            revision: 0,
        })
    }

    pub fn write(
        &mut self,
        gpu: &Gpu,
        ui: &UiState,
        atlas: &GlyphAtlas,
        shared: &Shared,
        panels: PlacedPanels,
    ) {
        self.corner = panels.corner;
        let placement = panels.placement(IVec2::ZERO, IVec2::ZERO);
        self.placement.write(gpu, &[placement]);
        let portraits = panels.places.iter().zip(&ui.picture().portraits);
        self.portraits = portraits
            .map(|portrait| panels.bind_portrait(gpu, shared, portrait))
            .collect();
        if self.revision == ui.revision() {
            return;
        }
        self.revision = ui.revision();
        let picture = ui.picture();
        let glyphs = picture.glyphs.iter().map(|glyph| place(glyph, atlas));
        let glyphs: Vec<PlacedGlyph> = glyphs.collect();
        if self.glyphs.write(gpu, &glyphs) {
            let (glyphs, placement) = (&self.glyphs.buffer, &self.placement);
            self.glyph_bindings = text_pass::bind(gpu, glyphs, placement, shared);
        }
        let shades: Vec<_> = picture.shades.iter().map(ShadeRecord::from).collect();
        if self.shades.write(gpu, &shades) {
            self.shade_bindings = bind_shades(gpu, &self.shades, &self.placement);
        }
    }

    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass,
        picture: &UiPicture,
        made: MadeGlyphs,
        size: [u32; 2],
    ) {
        let whole = Rect::at(IVec2::ZERO, ivec2(size[0] as i32, size[1] as i32));
        for step in &picture.steps {
            match step {
                Step::Shades(range) => {
                    pass.set_pipeline(&self.shade);
                    pass.set_bind_group(1, &self.shade_bindings.group, &[]);
                    pass.draw(0..6, range.clone());
                }
                Step::Glyphs(range) => {
                    pass.set_pipeline(made.pipeline);
                    pass.set_bind_group(1, &self.glyph_bindings.group, &[]);
                    draw_glyphs(pass, range);
                }
                Step::Portrait(number) => {
                    let visible = picture.portraits[*number].visible;
                    let moved = Rect::at(visible.low + self.corner, visible.size());
                    let area = moved.overlap(&whole);
                    if area.is_empty() {
                        continue;
                    }
                    set_scissor(pass, &area);
                    let portrait = &self.portraits[*number];
                    made.halo.replace(pass, &portrait.depth);
                    draw_portraits(pass, &made, &portrait.glyphs);
                    set_scissor(pass, &whole);
                }
            }
        }
    }
}

/// What it takes to draw the glyphs that the graphics card made.
pub(super) struct MadeGlyphs<'a> {
    pub pipeline: &'a wgpu::RenderPipeline,
    /// How many there are.
    pub draws: &'a wgpu::Buffer,
    /// Keeps the world from cutting into portraits.
    pub halo: &'a HaloPass,
}

/// All portraits share one list of glyphs, so the scissor has to cut out one of them.
fn draw_portraits(pass: &mut wgpu::RenderPass, made: &MadeGlyphs, portrait: &Bindings) {
    pass.set_pipeline(made.pipeline);
    pass.set_bind_group(1, &portrait.group, &[]);
    pass.draw_indexed_indirect(made.draws, 2 * DRAW_BYTES);
    pass.draw_indexed_indirect(made.draws, 3 * DRAW_BYTES);
}

fn draw_glyphs(pass: &mut wgpu::RenderPass, range: &Range<u32>) {
    for first in range.clone().step_by(GLYPHS_IN_BATCH as usize) {
        let count = (range.end - first).min(GLYPHS_IN_BATCH);
        pass.draw_indexed(0..count * INDICES, (first * CORNERS) as i32, 0..1);
    }
}

impl From<&Shade> for ShadeRecord {
    fn from(shade: &Shade) -> Self {
        Self {
            low: shade.area.low.as_vec2().to_array(),
            high: shade.area.high.as_vec2().to_array(),
            light: shade.light,
            padding: 0.0,
        }
    }
}

fn bind_shades(
    gpu: &Gpu,
    shades: &GrowingBuffer,
    placement: &GrowingBuffer,
) -> Bindings {
    Bindings::new(
        &gpu.device,
        "shades",
        wgpu::ShaderStages::VERTEX,
        &[
            Slot::Storage(&shades.buffer),
            Slot::Uniform(&placement.buffer),
        ],
    )
}

/// Multiplies what is there by the light that is left.
fn shade_pipeline(
    gpu: &Gpu,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    let dimmed = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::Src,
        operation: wgpu::BlendOperation::Add,
    };
    let target = wgpu::ColorTargetState {
        blend: Some(wgpu::BlendState {
            color: dimmed,
            alpha: wgpu::BlendComponent::REPLACE,
        }),
        ..PICTURE_FORMAT.into()
    };
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shade"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("shade_vertex_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: GLYPH_DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("shade_main"),
                compilation_options: Default::default(),
                targets: &[Some(target)],
            }),
            multiview_mask: None,
            cache: None,
        })
}

/// A character that the atlas lacks becomes a question mark.
fn place(glyph: &UiGlyph, atlas: &GlyphAtlas) -> PlacedGlyph {
    let index_of = |character| atlas.characters().index_of(character);
    let character = index_of(glyph.character).or_else(|| index_of('?'));
    let colour = glyph.ink.colour * (1.0 + glyph.ink.glow * GLOW_GAIN);
    PlacedGlyph {
        position: glyph.position.to_array(),
        depth: 0.0,
        colour: pack_hdr(colour.to_array()),
        shape: character.unwrap_or(0) | (glyph.size.index() as u32) << 10,
        slope: 0,
    }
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
