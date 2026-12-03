use crate::frame_renderer::FrameRenderer;
use crate::gpu::create_texture;
use crate::scene::Scene;

/// Renders scenes into a texture on a GPU device the caller owns, such as an
/// editor's, instead of into a window.
pub struct TextureRenderer {
    frame: FrameRenderer,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    encoded_view: wgpu::TextureView,
}

impl TextureRenderer {
    /// Shaders output linear colour, so the texture is sRGB to store it.
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
    /// The same bytes read without sRGB decoding.
    pub const ENCODED_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, size: [u32; 2]) -> Self {
        let frame = FrameRenderer::new(device, queue, Self::FORMAT, size);
        let texture = create_target(device, frame.size());
        Self {
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            encoded_view: create_encoded_view(&texture),
            texture,
            frame,
        }
    }

    pub fn new_scene(&self) -> Scene {
        Scene::new(self.character_width(), self.size())
    }

    /// Width of one character at scale 1, in world units.
    pub fn character_width(&self) -> f32 {
        self.frame.character_width()
    }

    pub fn size(&self) -> [u32; 2] {
        self.frame.size()
    }

    /// Replaces the texture, so a view taken before this call is stale.
    pub fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        if size.map(|side| side.max(1)) == self.size() {
            return;
        }
        self.frame.resize(device, size);
        self.texture = create_target(device, self.frame.size());
        self.view = self
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.encoded_view = create_encoded_view(&self.texture);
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
        self.frame.encode(device, queue, scene, &self.view)
    }
}

fn create_target(device: &wgpu::Device, size: [u32; 2]) -> wgpu::Texture {
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT
        | wgpu::TextureUsages::TEXTURE_BINDING
        | wgpu::TextureUsages::COPY_SRC;
    let format = TextureRenderer::FORMAT;
    let view_formats = [TextureRenderer::ENCODED_FORMAT];
    create_texture(device, "rendered scene", size, format, usage, &view_formats)
}

fn create_encoded_view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        format: Some(TextureRenderer::ENCODED_FORMAT),
        ..Default::default()
    })
}
