use super::frame_scene::{Draw, Draws};
use super::kinds::{KindPipelines, KindStore};
use super::mesh_pool::{MeshBuffers, MeshPool};
use super::targets::Targets;

type ChoosePipeline = fn(&KindPipelines) -> &wgpu::RenderPipeline;

/// Draws the hidden 3D render, mirrors and their images included.
pub(crate) fn encode(
    encoder: &mut wgpu::CommandEncoder,
    frame: &wgpu::BindGroup,
    targets: &Targets,
    kinds: &KindStore,
    (pool, buffers): (&MeshPool, &MeshBuffers),
    draws: &Draws,
) {
    let mut pass = begin(encoder, targets);
    pass.set_bind_group(0, frame, &[]);
    buffers.bind(&mut pass);
    let mut draw_all = |draws: &[Draw], choose: ChoosePipeline| {
        for draw in draws {
            pass.set_pipeline(choose(kinds.get(draw.kind)));
            pool.draw(&mut pass, draw);
        }
    };
    draw_all(&draws.visible, |kind| &kind.geometry);
    if draws.mirrors.is_empty() {
        return;
    }
    draw_all(&draws.mirrors, |kind| &kind.glass);
    draw_all(&draws.mirrors, |kind| &kind.clear_glass);
    draw_all(&draws.mirrored, |kind| &kind.mirrored);
}

fn begin<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    targets: &Targets,
) -> wgpu::RenderPass<'a> {
    let colours = targets.surfaces.each_ref().map(|view| {
        Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })
    });
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("geometry"),
        color_attachments: &colours,
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &targets.depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(0),
                store: wgpu::StoreOp::Store,
            }),
        }),
        ..Default::default()
    });
    pass.set_stencil_reference(1);
    pass
}
