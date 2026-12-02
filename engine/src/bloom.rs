use crate::glyph_pass::EMISSIVE_FORMAT;
use crate::gpu::{
    ADDITIVE_BLENDING, layout_entry, linear_sampler, sampler_binding, texture_binding,
};

const LEVEL_COUNT: u32 = 6;
const FULLSCREEN_TRIANGLE_VERTICES: u32 = 3;

/// Blurs the emissive target into a glow and adds it to the frame. The cost depends
/// on the screen size, not on how many glyphs glow.
pub struct Bloom {
    levels: Vec<Level>,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    downsample: wgpu::RenderPipeline,
    upsample: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
}

struct Level {
    view: wgpu::TextureView,
    sampled_by: wgpu::BindGroup,
}

impl Bloom {
    pub fn new(
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        size: [u32; 2],
    ) -> Self {
        let layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("bloom"),
                entries: &[
                    layout_entry(0, wgpu::ShaderStages::FRAGMENT, texture_binding()),
                    layout_entry(1, wgpu::ShaderStages::FRAGMENT, sampler_binding()),
                ],
            });
        let sampler = linear_sampler(device);
        let pipelines = BloomPipelines::new(device, &layout, surface_format);
        Self {
            levels: create_levels(device, &layout, &sampler, size),
            layout,
            sampler,
            downsample: pipelines.downsample,
            upsample: pipelines.upsample,
            composite: pipelines.composite,
        }
    }

    pub fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        self.levels = create_levels(device, &self.layout, &self.sampler, size);
    }

    pub fn emissive_view(&self) -> &wgpu::TextureView {
        &self.levels[0].view
    }

    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let black = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        for pair in self.levels.windows(2) {
            let [larger, smaller] = pair else { continue };
            run_pass(encoder, &self.downsample, larger, &smaller.view, black);
        }
        for pair in self.levels[1..].windows(2).rev() {
            let [larger, smaller] = pair else { continue };
            run_pass(
                encoder,
                &self.upsample,
                smaller,
                &larger.view,
                wgpu::LoadOp::Load,
            );
        }
        run_pass(
            encoder,
            &self.composite,
            &self.levels[1],
            target,
            wgpu::LoadOp::Load,
        );
    }
}

fn run_pass(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    source: &Level,
    target: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("bloom"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &source.sampled_by, &[]);
    pass.draw(0..FULLSCREEN_TRIANGLE_VERTICES, 0..1);
}

fn create_levels(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    [width, height]: [u32; 2],
) -> Vec<Level> {
    (0..LEVEL_COUNT)
        .map(|level| [(width >> level).max(1), (height >> level).max(1)])
        .map(|size| create_level(device, layout, sampler, size))
        .collect()
}

fn create_level(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    [width, height]: [u32; 2],
) -> Level {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("bloom level"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: EMISSIVE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let sampled_by = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("bloom level"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    Level { view, sampled_by }
}

struct BloomPipelines {
    downsample: wgpu::RenderPipeline,
    upsample: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
}

impl BloomPipelines {
    fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        surface_format: wgpu::TextureFormat,
    ) -> Self {
        let shader =
            device.create_shader_module(wgpu::include_wgsl!("shaders/bloom.wgsl"));
        let pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("bloom"),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
        let build = |entry_point, format, blend| {
            let target = wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            };
            fullscreen_pipeline(device, &pipeline_layout, &shader, entry_point, target)
        };
        Self {
            downsample: build("downsample", EMISSIVE_FORMAT, None),
            upsample: build("upsample", EMISSIVE_FORMAT, Some(ADDITIVE_BLENDING)),
            composite: build("composite", surface_format, Some(ADDITIVE_BLENDING)),
        }
    }
}

fn fullscreen_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    fragment_entry_point: &str,
    target: wgpu::ColorTargetState,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fragment_entry_point),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("fullscreen"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment_entry_point),
            compilation_options: Default::default(),
            targets: &[Some(target)],
        }),
        multiview_mask: None,
        cache: None,
    })
}
