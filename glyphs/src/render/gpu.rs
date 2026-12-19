/// The connection to the graphics card.
#[derive(Clone)]
pub(crate) struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

#[derive(Debug, thiserror::Error)]
pub enum GpuError {
    #[error("no graphics card can draw glyphs")]
    NoAdapter(#[from] wgpu::RequestAdapterError),
    #[error("the graphics card lacks something glyphs need")]
    NoDevice(#[from] wgpu::RequestDeviceError),
}

const FEATURES: wgpu::Features = wgpu::Features::DEPTH32FLOAT_STENCIL8
    .union(wgpu::Features::RG11B10UFLOAT_RENDERABLE);

impl Gpu {
    /// Also gives what Bevy wants to know about the graphics card.
    pub fn request() -> Result<(wgpu::Instance, wgpu::Adapter, Self), GpuError> {
        let instance = wgpu::Instance::default();
        let adapter = request_adapter(&instance)?;
        let gpu = Self::on(&adapter)?;
        Ok((instance, adapter, gpu))
    }

    #[cfg(test)]
    pub fn headless() -> Result<Self, GpuError> {
        Self::request().map(|(_, _, gpu)| gpu)
    }

    fn on(adapter: &wgpu::Adapter) -> Result<Self, GpuError> {
        let timing = wgpu::Features::TIMESTAMP_QUERY
            | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        let descriptor = wgpu::DeviceDescriptor {
            label: Some("glyphs"),
            required_features: FEATURES | (adapter.features() & timing),
            required_limits: adapter.limits(),
            ..Default::default()
        };
        let request = adapter.request_device(&descriptor);
        let (device, queue) = pollster::block_on(request)?;
        Ok(Self { device, queue })
    }
}

fn request_adapter(instance: &wgpu::Instance) -> Result<wgpu::Adapter, GpuError> {
    let options = wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    };
    Ok(pollster::block_on(instance.request_adapter(&options))?)
}
