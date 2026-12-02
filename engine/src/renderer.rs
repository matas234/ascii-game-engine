use std::sync::Arc;

use wgpu::CurrentSurfaceTexture;
use winit::window::Window;

use crate::frame_renderer::FrameRenderer;
use crate::scene::Scene;

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    frame: FrameRenderer,
}

// 1. Instance is the entry point to wgpu. It finds the graphics backends on the
//    machine (DirectX 12 or Vulkan on Windows, Metal on macOS, Vulkan on Linux).
// 2. Surface is the window's drawable area. It's created from the Arc<Window>. The
//    Arc keeps the window alive for as long as the surface exists, which is why the
//    surface is typed Surface<'static>.
// 3. Adapter is the GPU, or software renderer, that wgpu picks. We ask for one that
//    can draw to our surface.
// 4. Device and Queue are the GPU connection. The device creates resources, and the
//    queue receives the work we submit and the frames we present.
// 5. SurfaceConfiguration sets the surface's format, size and present mode.
//    get_default_config fills in sensible values for the adapter, and configure
//    applies them.
impl Renderer {
    pub async fn new(window: Arc<Window>, vsync: bool) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::default();
        let surface = instance
            .create_surface(window)
            .expect("failed to create surface");
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .expect("no suitable GPU adapter found");
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .expect("failed to create device");
        let config =
            surface_config(&surface, &adapter, [size.width, size.height], vsync);
        surface.configure(&device, &config);
        let size = [config.width, config.height];
        Self {
            frame: FrameRenderer::new(&device, &queue, config.format, size),
            surface,
            device,
            queue,
            config,
        }
    }

    /// Width of one character at scale 1, in world units.
    pub fn character_width(&self) -> f32 {
        self.frame.character_width()
    }

    // returns early on a zero width or height, because a minimised window reports
    // that, and a zero-sized surface is invalid.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.frame.resize(&self.device, [width, height]);
    }

    pub fn render(&mut self, scene: &Scene) {
        let Some(frame) = self.acquire_frame() else {
            return;
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let encoder = self.frame.encode(&self.device, &self.queue, scene, &view);
        self.queue.submit(std::iter::once(encoder.finish()));
        self.queue.present(frame);
    }

    fn acquire_frame(&mut self) -> Option<wgpu::SurfaceTexture> {
        match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(frame)
            | CurrentSurfaceTexture::Suboptimal(frame) => Some(frame),
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                None
            }
            CurrentSurfaceTexture::Timeout
            | CurrentSurfaceTexture::Occluded
            | CurrentSurfaceTexture::Validation => None,
        }
    }
}

/// Shaders output linear colour, so the surface must be sRGB to display it correctly.
fn surface_config(
    surface: &wgpu::Surface,
    adapter: &wgpu::Adapter,
    [width, height]: [u32; 2],
    vsync: bool,
) -> wgpu::SurfaceConfiguration {
    let mut config = surface
        .get_default_config(adapter, width.max(1), height.max(1))
        .expect("surface is not supported by adapter");
    let formats = surface.get_capabilities(adapter).formats;
    if let Some(&srgb) = formats.iter().find(|format| format.is_srgb()) {
        config.format = srgb;
    }
    if !vsync {
        config.present_mode = wgpu::PresentMode::AutoNoVsync;
    }
    config
}
