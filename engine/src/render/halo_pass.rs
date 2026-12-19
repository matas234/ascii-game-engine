use super::bindings::{Bindings, Slot};
use super::gpu::Gpu;
use super::pipelines::{self, layout};
use super::shader_modules::{ShaderError, ShaderModules};
use super::targets::{HALO_FORMAT, Targets};

/// Spreads the nearest depth over a few pixels, for the dark gap around things.
pub(crate) struct HaloPass {
    pipeline: wgpu::ComputePipeline,
    bindings: Bindings,
}

impl HaloPass {
    pub fn new(
        gpu: &Gpu,
        modules: &ShaderModules,
        targets: &Targets,
    ) -> Result<Self, ShaderError> {
        let bindings = bind(gpu, targets);
        let layout = layout(&gpu.device, &[&bindings.layout]);
        let module = modules.halo()?;
        Ok(Self {
            pipeline: pipelines::compute(&gpu.device, &layout, &module, "spread_depth"),
            bindings,
        })
    }

    pub fn resize(&mut self, gpu: &Gpu, targets: &Targets) {
        self.bindings = bind(gpu, targets);
    }

    pub fn encode(&self, encoder: &mut wgpu::CommandEncoder, size: [u32; 2]) {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("halo"),
            timestamp_writes: None,
        });
        // One workgroup covers 8 x 8 texels, and the halo is half size.
        let [columns, rows] = size.map(|side| side.div_ceil(16));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bindings.group, &[]);
        pass.dispatch_workgroups(columns, rows, 1);
    }
}

fn bind(gpu: &Gpu, targets: &Targets) -> Bindings {
    Bindings::compute(
        &gpu.device,
        "halo",
        &[
            Slot::Depth(&targets.depth_only),
            Slot::Image(&targets.halo, HALO_FORMAT),
        ],
    )
}
