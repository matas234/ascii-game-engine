use super::frame_scene::Draw;
use super::gpu::Gpu;
use super::kinds::KindStore;
use super::mesh_pool::{MeshBuffers, MeshPool};
use super::shadow::{SHADOW_FORMAT, SHADOW_MAP_SIDE};

/// Draws the world's depth as the sun sees it.
pub(crate) struct ShadowPass {
    pub map: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
}

impl ShadowPass {
    pub fn new(gpu: &Gpu) -> Self {
        let map = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow map"),
            size: wgpu::Extent3d {
                width: SHADOW_MAP_SIDE,
                height: SHADOW_MAP_SIDE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SHADOW_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        Self {
            map: map.create_view(&wgpu::TextureViewDescriptor::default()),
            sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("shadow"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                compare: Some(wgpu::CompareFunction::LessEqual),
                ..Default::default()
            }),
        }
    }

    pub fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
        kinds: &KindStore,
        (pool, buffers): (&MeshPool, &MeshBuffers),
        draws: &[Draw],
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadows"),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.map,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, frame, &[]);
        buffers.bind(&mut pass);
        for draw in draws {
            pass.set_pipeline(&kinds.get(draw.kind).shadow);
            pool.draw(&mut pass, draw);
        }
    }
}
