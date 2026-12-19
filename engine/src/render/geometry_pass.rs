use super::frame_scene::{Draw, Draws, PortraitDraws};
use super::kinds::{KindPipelines, KindStore};
use super::mesh_pool::{MeshBuffers, MeshPool};
use super::targets::Targets;
use crate::ui::Rect;

type ChoosePipeline = fn(&KindPipelines) -> &wgpu::RenderPipeline;

/// Draws the hidden 3D render, mirrors and their images included.
pub(crate) fn encode(
    encoder: &mut wgpu::CommandEncoder,
    frame: &wgpu::BindGroup,
    targets: &Targets,
    kinds: &KindStore,
    (pool, buffers): (&MeshPool, &MeshBuffers),
    draws: &Draws,
    blank: &wgpu::RenderPipeline,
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
    if !draws.mirrors.is_empty() {
        draw_all(&draws.mirrors, |kind| &kind.glass);
        draw_all(&draws.mirrors, |kind| &kind.clear_glass);
        draw_all(&draws.mirrored, |kind| &kind.mirrored);
    }
    let portraits = draws.portraits.iter();
    portraits
        .for_each(|portrait| draw_portrait(&mut pass, portrait, kinds, pool, blank));
}

/// Draws an object in place of the part of the world that its panel covers anyway.
fn draw_portrait(
    pass: &mut wgpu::RenderPass,
    portrait: &PortraitDraws,
    kinds: &KindStore,
    pool: &MeshPool,
    blank: &wgpu::RenderPipeline,
) {
    set_scissor(pass, &portrait.area);
    pass.set_pipeline(blank);
    pass.draw(0..3, 0..1);
    for draw in &portrait.parts {
        pass.set_pipeline(&kinds.get(draw.kind).geometry);
        pool.draw(pass, draw);
    }
}

/// `area` has to be within the targets.
pub(super) fn set_scissor(pass: &mut wgpu::RenderPass, area: &Rect) {
    let [low, size] = [area.low, area.size()].map(|side| side.as_uvec2());
    pass.set_scissor_rect(low.x, low.y, size.x, size.y);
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
