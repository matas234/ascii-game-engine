use std::sync::Arc;

use winit::window::Window;

/// The connection to the graphics card.
pub(crate) struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

#[derive(Debug, thiserror::Error)]
pub enum GpuError {
    #[error("no graphics card can run the engine")]
    NoAdapter(#[from] wgpu::RequestAdapterError),
    #[error("the graphics card lacks something the engine needs")]
    NoDevice(#[from] wgpu::RequestDeviceError),
    #[error("cannot draw to the window")]
    NoSurface(#[from] wgpu::CreateSurfaceError),
    #[error("the window and the graphics card do not work together")]
    UnsupportedSurface,
}

const FEATURES: wgpu::Features = wgpu::Features::DEPTH32FLOAT_STENCIL8
    .union(wgpu::Features::RG11B10UFLOAT_RENDERABLE);

impl Gpu {
    pub fn headless() -> Result<Self, GpuError> {
        let instance = wgpu::Instance::default();
        let adapter = request_adapter(&instance, None)?;
        Self::on(&adapter)
    }

    pub fn for_window(
        window: Arc<Window>,
        vsync: bool,
    ) -> Result<(Self, WindowSurface), GpuError> {
        let size = window.inner_size();
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window)?;
        let adapter = request_adapter(&instance, Some(&surface))?;
        let gpu = Self::on(&adapter)?;
        let size = [size.width, size.height];
        let surface = WindowSurface::new(&gpu, surface, &adapter, size, vsync)?;
        Ok((gpu, surface))
    }

    fn on(adapter: &wgpu::Adapter) -> Result<Self, GpuError> {
        let timing = wgpu::Features::TIMESTAMP_QUERY
            | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        let descriptor = wgpu::DeviceDescriptor {
            label: Some("engine"),
            required_features: FEATURES | (adapter.features() & timing),
            required_limits: adapter.limits(),
            ..Default::default()
        };
        let request = adapter.request_device(&descriptor);
        let (device, queue) = pollster::block_on(request)?;
        Ok(Self { device, queue })
    }
}

fn request_adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface>,
) -> Result<wgpu::Adapter, GpuError> {
    let options = wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: surface,
        ..Default::default()
    };
    Ok(pollster::block_on(instance.request_adapter(&options))?)
}

/// The part of a window that is drawn to.
pub(crate) struct WindowSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

impl WindowSurface {
    fn new(
        gpu: &Gpu,
        surface: wgpu::Surface<'static>,
        adapter: &wgpu::Adapter,
        [width, height]: [u32; 2],
        vsync: bool,
    ) -> Result<Self, GpuError> {
        let mut config = surface
            .get_default_config(adapter, width.max(1), height.max(1))
            .ok_or(GpuError::UnsupportedSurface)?;
        let formats = surface.get_capabilities(adapter).formats;
        // Shaders write linear colour, so the surface has to convert it to sRGB.
        config.format = formats
            .into_iter()
            .find(wgpu::TextureFormat::is_srgb)
            .unwrap_or(config.format);
        config.present_mode = match vsync {
            true => wgpu::PresentMode::AutoVsync,
            false => wgpu::PresentMode::AutoNoVsync,
        };
        surface.configure(&gpu.device, &config);
        Ok(Self { surface, config })
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    pub fn size(&self) -> [u32; 2] {
        [self.config.width, self.config.height]
    }

    pub fn resize(&mut self, gpu: &Gpu, [width, height]: [u32; 2]) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.surface.configure(&gpu.device, &self.config);
    }

    /// The next picture to draw into. `None` when the window cannot take one now.
    pub fn acquire(&self, gpu: &Gpu) -> Option<wgpu::SurfaceTexture> {
        use wgpu::CurrentSurfaceTexture as Acquired;
        match self.surface.get_current_texture() {
            Acquired::Success(texture) | Acquired::Suboptimal(texture) => Some(texture),
            Acquired::Outdated | Acquired::Lost => {
                self.surface.configure(&gpu.device, &self.config);
                None
            }
            Acquired::Timeout | Acquired::Occluded | Acquired::Validation => None,
        }
    }
}
