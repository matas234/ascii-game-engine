use crate::bloom::Bloom;
use crate::glyph_pass::{DEPTH_FORMAT, GlyphPass};
use crate::gpu::{colour_attachment, create_texture};
use crate::occluder_pass::OccluderPass;
use crate::scene::Scene;

/// The occluder pass, glyph pass, bloom and depth buffer that draw a frame
/// into a target of a fixed format, shared by the window and by texture
/// renderers.
pub(crate) struct FrameRenderer {
    occluder_pass: OccluderPass,
    glyph_pass: GlyphPass,
    bloom: Bloom,
    depth_view: wgpu::TextureView,
    size: [u32; 2],
}

impl FrameRenderer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        size: [u32; 2],
    ) -> Self {
        let size = size.map(|side| side.max(1));
        let occluder_pass = OccluderPass::new(device, size);
        let occluder_depth = occluder_pass.depth_view();
        Self {
            glyph_pass: GlyphPass::new(device, queue, format, occluder_depth),
            occluder_pass,
            bloom: Bloom::new(device, format, size),
            depth_view: create_depth_view(device, size),
            size,
        }
    }

    /// Width of one character at scale 1, in world units.
    pub fn character_width(&self) -> f32 {
        self.glyph_pass.character_width()
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    pub fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        let size = size.map(|side| side.max(1));
        self.depth_view = create_depth_view(device, size);
        self.occluder_pass.resize(device, size);
        let occluder_depth = self.occluder_pass.depth_view();
        self.glyph_pass.set_occluder_depth(device, occluder_depth);
        self.bloom.resize(device, size);
        self.size = size;
    }

    /// Uploads the scene and records the passes that draw it into `target`.
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene,
        target: &wgpu::TextureView,
    ) -> wgpu::CommandEncoder {
        self.occluder_pass.prepare(device, queue, scene, self.size);
        self.glyph_pass.prepare(device, queue, scene);
        self.glyph_pass.write_globals(queue, scene, self.size);
        let descriptor = wgpu::CommandEncoderDescriptor::default();
        let mut encoder = device.create_command_encoder(&descriptor);
        self.occluder_pass.draw(&mut encoder);
        self.draw_glyphs(&mut encoder, target);
        self.bloom.draw(&mut encoder, target);
        encoder
    }

    fn draw_glyphs(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
    ) {
        let clear = |colour| wgpu::LoadOp::Clear(colour);
        let emissive = self.bloom.emissive_view();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("glyphs"),
            color_attachments: &[
                Some(colour_attachment(target, clear(wgpu::Color::BLACK))),
                Some(colour_attachment(emissive, clear(wgpu::Color::TRANSPARENT))),
            ],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.glyph_pass.draw(&mut pass);
    }
}

fn create_depth_view(device: &wgpu::Device, size: [u32; 2]) -> wgpu::TextureView {
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
    let texture = create_texture(device, "depth", size, DEPTH_FORMAT, usage, &[]);
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}
