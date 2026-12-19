use bevy::render::RenderPlugin;
use bevy::render::renderer::{
    RenderAdapter, RenderAdapterInfo, RenderDevice, RenderInstance, RenderQueue,
};
use bevy::render::settings::{RenderCreation, RenderResources};

use crate::render::{Gpu, GpuError};

/// The graphics card, opened with what glyphs need. Bevy would panic where this gives
/// an error.
pub struct GlyphGpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    gpu: Gpu,
}

impl GlyphGpu {
    pub fn request() -> Result<Self, GpuError> {
        let (instance, adapter, gpu) = Gpu::request()?;
        Ok(Self {
            instance,
            adapter,
            gpu,
        })
    }

    /// Put it into `DefaultPlugins` with `set`, in place of Bevy's own.
    pub fn render_plugin(&self) -> RenderPlugin {
        let resources = RenderResources(
            RenderDevice::new(self.gpu.device.clone()),
            RenderQueue::new(self.gpu.queue.clone()),
            RenderAdapterInfo::new(self.adapter.get_info()),
            RenderAdapter::new(self.adapter.clone()),
            RenderInstance::new(self.instance.clone()),
        );
        RenderPlugin {
            render_creation: RenderCreation::Manual(Box::new(resources)),
            ..Default::default()
        }
    }

    pub(crate) fn gpu(&self) -> Gpu {
        self.gpu.clone()
    }
}
