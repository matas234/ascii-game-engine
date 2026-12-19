//! Short ways to make the few shapes of pipeline the engine needs.

use super::mesh_pool::VERTEX_LAYOUT;
use super::targets::{DEPTH_FORMAT, GLYPH_DEPTH_FORMAT, SURFACE_FORMATS};

pub(crate) fn layout(
    device: &wgpu::Device,
    groups: &[&wgpu::BindGroupLayout],
) -> wgpu::PipelineLayout {
    let groups: Vec<_> = groups.iter().copied().map(Some).collect();
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &groups,
        immediate_size: 0,
    })
}

pub(crate) fn compute(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    entry_point: &str,
) -> wgpu::ComputePipeline {
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(entry_point),
        layout: Some(layout),
        module,
        entry_point: Some(entry_point),
        compilation_options: Default::default(),
        cache: None,
    })
}

/// How a pipeline treats the stencil, which is 1 inside a mirror's glass.
#[derive(Clone, Copy)]
pub(crate) enum Glass {
    Ignore,
    Mark,
    Inside,
}

impl Glass {
    fn stencil(self) -> wgpu::StencilState {
        let face = |compare, pass_op| wgpu::StencilFaceState {
            compare,
            pass_op,
            fail_op: wgpu::StencilOperation::Keep,
            depth_fail_op: wgpu::StencilOperation::Keep,
        };
        let face = match self {
            Self::Ignore => return wgpu::StencilState::default(),
            Self::Mark => {
                let replace = wgpu::StencilOperation::Replace;
                face(wgpu::CompareFunction::Always, replace)
            }
            Self::Inside => {
                let keep = wgpu::StencilOperation::Keep;
                face(wgpu::CompareFunction::Equal, keep)
            }
        };
        wgpu::StencilState {
            front: face,
            back: face,
            read_mask: 0xff,
            write_mask: 0xff,
        }
    }
}

pub(crate) fn geometry(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    fragment: &str,
    glass: Glass,
) -> wgpu::RenderPipeline {
    let targets = SURFACE_FORMATS.map(|format| Some(format.into()));
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fragment),
        layout: Some(layout),
        vertex: mesh_vertices(module, "vertex_main"),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(depth_state(wgpu::CompareFunction::Less, glass.stencil())),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Empties the depth inside a mirror's glass and leaves its colours alone.
pub(crate) fn clear_glass(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    let targets = SURFACE_FORMATS.map(|format| {
        Some(wgpu::ColorTargetState {
            format,
            blend: None,
            write_mask: wgpu::ColorWrites::empty(),
        })
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("clear glass"),
        layout: Some(layout),
        vertex: mesh_vertices(module, "vertex_main"),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(depth_state(
            wgpu::CompareFunction::Always,
            Glass::Inside.stencil(),
        )),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("clear_depth_main"),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub(crate) fn shadow(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("shadow"),
        layout: Some(layout),
        vertex: mesh_vertices(module, "shadow_vertex_main"),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: super::shadow::SHADOW_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState {
                constant: 0,
                slope_scale: 1.5,
                clamp: 0.0,
            },
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: None,
        multiview_mask: None,
        cache: None,
    })
}

/// One triangle over the whole target.
pub(crate) fn fullscreen(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    fragment: &str,
    target: wgpu::ColorTargetState,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fragment),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("fullscreen_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(target)],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Writes depth over the whole target, whatever was there. Leaves `colours` alone.
pub(crate) fn halo(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    colours: &[Option<wgpu::ColorTargetState>],
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("halo"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("halo_vertex_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: GLYPH_DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("halo_main"),
            compilation_options: Default::default(),
            targets: colours,
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Makes the hidden render empty and infinitely far.
pub(crate) fn blank(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    let targets = SURFACE_FORMATS.map(|format| Some(format.into()));
    let always = wgpu::CompareFunction::Always;
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("blank"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("blank_vertex_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(depth_state(always, wgpu::StencilState::default())),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("blank_main"),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn mesh_vertices<'a>(
    module: &'a wgpu::ShaderModule,
    entry_point: &'a str,
) -> wgpu::VertexState<'a> {
    const BUFFERS: &[Option<wgpu::VertexBufferLayout>] = &[Some(VERTEX_LAYOUT)];
    wgpu::VertexState {
        module,
        entry_point: Some(entry_point),
        compilation_options: Default::default(),
        buffers: BUFFERS,
    }
}

fn depth_state(
    compare: wgpu::CompareFunction,
    stencil: wgpu::StencilState,
) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(true),
        depth_compare: Some(compare),
        stencil,
        bias: wgpu::DepthBiasState::default(),
    }
}
