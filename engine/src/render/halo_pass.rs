use super::bindings::{Bindings, Slot};
use super::gpu::Gpu;
use super::growing_buffer::GrowingBuffer;
use super::page::{Page, Placement};
use super::pipelines::{self, layout};
use super::shader_modules::{ShaderError, ShaderModules};
use super::targets::{PICTURE_FORMAT, Targets};

/// Writes the depth that glyphs are tested against, which keeps a dark gap around
/// things that stand in front of others.
pub(crate) struct HaloPass {
    pipeline: wgpu::RenderPipeline,
    /// The same for passes that draw into the picture.
    in_picture: wgpu::RenderPipeline,
    /// Where the world is in the picture.
    placement: GrowingBuffer,
    bindings: Bindings,
}

impl HaloPass {
    pub fn new(
        gpu: &Gpu,
        modules: &ShaderModules,
        frame: &wgpu::BindGroupLayout,
        page: &Page,
    ) -> Result<Self, ShaderError> {
        let placement =
            GrowingBuffer::new(gpu, "halo placement", wgpu::BufferUsages::UNIFORM);
        let bindings = bind(gpu, page, &placement);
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
            placement,
            bindings,
        })
    }

    pub fn resize(&mut self, gpu: &Gpu, page: &Page) {
        self.bindings = bind(gpu, page, &self.placement);
    }

    pub fn place(&mut self, gpu: &Gpu, placement: Placement) {
        self.placement.write(gpu, &[placement]);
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

    /// Puts the depth of another part of the page where a portrait is drawn.
    pub fn replace(&self, pass: &mut wgpu::RenderPass, portrait: &Bindings) {
        pass.set_pipeline(&self.in_picture);
        pass.set_bind_group(1, &portrait.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

pub(super) fn bind(gpu: &Gpu, page: &Page, placement: &GrowingBuffer) -> Bindings {
    Bindings::new(
        &gpu.device,
        "halo",
        wgpu::ShaderStages::FRAGMENT,
        &[
            Slot::Depth(&page.depth_only),
            Slot::Uniform(&placement.buffer),
        ],
    )
}
