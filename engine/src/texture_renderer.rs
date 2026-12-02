use crate::bloom::Bloom;
use crate::glyph_pass::GlyphPass;
use crate::renderer::{FramePasses, create_depth_view};
use crate::scene::Scene;

/// Renders scenes into a texture on a GPU device the caller owns, such as an
/// editor's, instead of into a window.
pub struct TextureRenderer {
    glyph_pass: GlyphPass,
    bloom: Bloom,
    depth_view: wgpu::TextureView,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    encoded_view: wgpu::TextureView,
    size: [u32; 2],
}

impl TextureRenderer {
    /// Shaders output linear colour, so the texture is sRGB to store it.
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
    /// The same bytes read without sRGB decoding.
    pub const ENCODED_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, size: [u32; 2]) -> Self {
        let size = size.map(|side| side.max(1));
        let texture = create_texture(device, size);
        Self {
            glyph_pass: GlyphPass::new(device, queue, Self::FORMAT),
            bloom: Bloom::new(device, Self::FORMAT, size),
            depth_view: create_depth_view(device, size),
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            encoded_view: create_encoded_view(&texture),
            texture,
            size,
        }
    }

    pub fn new_scene(&self) -> Scene {
        Scene::new(self.glyph_pass.character_width())
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// Replaces the texture, so a view taken before this call is stale.
    pub fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        let size = size.map(|side| side.max(1));
        if size == self.size {
            return;
        }
        self.texture = create_texture(device, size);
        self.view = self
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.encoded_view = create_encoded_view(&self.texture);
        self.depth_view = create_depth_view(device, size);
        self.bloom.resize(device, size);
        self.size = size;
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene,
    ) {
        let encoder = self.encode(device, queue, scene);
        queue.submit(std::iter::once(encoder.finish()));
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// A view that samples the stored sRGB bytes as they are, for UI libraries
    /// such as egui that treat texture colours as already gamma-encoded.
    /// Sampling `view` instead would show the render too dark there.
    pub fn encoded_view(&self) -> &wgpu::TextureView {
        &self.encoded_view
    }

    pub(crate) fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    pub(crate) fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene,
    ) -> wgpu::CommandEncoder {
        self.glyph_pass.prepare(device, queue, scene);
        self.glyph_pass.write_globals(queue, scene, self.size);
        let descriptor = wgpu::CommandEncoderDescriptor::default();
        let mut encoder = device.create_command_encoder(&descriptor);
        let passes = FramePasses {
            glyph_pass: &self.glyph_pass,
            bloom: &self.bloom,
            depth_view: &self.depth_view,
        };
        passes.encode(&mut encoder, &self.view);
        encoder
    }
}

fn create_texture(device: &wgpu::Device, [width, height]: [u32; 2]) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rendered scene"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TextureRenderer::FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[TextureRenderer::ENCODED_FORMAT],
    })
}

fn create_encoded_view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        format: Some(TextureRenderer::ENCODED_FORMAT),
        ..Default::default()
    })
}
