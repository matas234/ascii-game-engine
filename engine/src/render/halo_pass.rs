use super::bindings::{Bindings, Slot};
use super::gpu::Gpu;
use super::pipelines::{self, layout};
use super::shader_modules::{ShaderError, ShaderModules};
use super::targets::{PICTURE_FORMAT, Targets};

/// Writes the depth that glyphs are tested against, which keeps a dark gap around
/// things that stand in front of others.
pub(crate) struct HaloPass {
    pipeline: wgpu::RenderPipeline,
    /// The same for passes that draw into the picture.
    in_picture: wgpu::RenderPipeline,
    bindings: Bindings,
}

impl HaloPass {
    pub fn new(
        gpu: &Gpu,
        modules: &ShaderModules,
        frame: &wgpu::BindGroupLayout,
        targets: &Targets,
    ) -> Result<Self, ShaderError> {
        let bindings = bind(gpu, targets);
        let layout = layout(&gpu.device, &[frame, &bindings.layout]);
        let module = modules.halo()?;
        let untouched = wgpu::ColorTargetState {
            write_mask: wgpu::ColorWrites::empty(),
            ..PICTURE_FORMAT.into()
        };
        let halo = |colours: &[Option<wgpu::ColorTargetState>]| {
            pipelines::halo(&gpu.device, &layout, &module, colours)
        };
        Ok(Self {
            pipeline: halo(&[]),
            in_picture: halo(&[Some(untouched)]),
            bindings,
        })
    }

    pub fn resize(&mut self, gpu: &Gpu, targets: &Targets) {
        self.bindings = bind(gpu, targets);
    }

    pub fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
        targets: &Targets,
    ) {
        let depth = wgpu::RenderPassDepthStencilAttachment {
            view: &targets.glyph_depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("halo"),
            depth_stencil_attachment: Some(depth),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(1, &self.bindings.group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Makes the depth what it was before solid glyphs went into it.
    pub fn restore(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.in_picture);
        pass.set_bind_group(1, &self.bindings.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn bind(gpu: &Gpu, targets: &Targets) -> Bindings {
    Bindings::new(
        &gpu.device,
        "halo",
        wgpu::ShaderStages::FRAGMENT,
        &[Slot::Depth(&targets.depth_only)],
    )
}
