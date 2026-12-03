use std::sync::Arc;

use wgpu::util::DeviceExt;

use crate::glyph_pass::DEPTH_FORMAT;
use crate::gpu::{create_texture, layout_entry, uniform_binding};
use crate::scene::{Occluder, Scene};

const INITIAL_CAPACITY: usize = 1024;
const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 1] =
    wgpu::vertex_attr_array![0 => Float32x3];

type Corners = [[f32; 3]; 3];

/// Draws the occluders into a depth texture of their own, which the glyph
/// pass reads to hide glyphs behind them. Nothing of them reaches the screen.
pub struct OccluderPass {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    matrix_buffer: wgpu::Buffer,
    still: Arc<[Occluder]>,
    still_buffer: Option<wgpu::Buffer>,
    moving_buffer: wgpu::Buffer,
    moving_count: u32,
    depth_view: wgpu::TextureView,
}

impl OccluderPass {
    pub fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        let matrix_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("occluder matrix"),
            size: size_of::<[[f32; 4]; 4]>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = bind_group_layout(device);
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("occluders"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: matrix_buffer.as_entire_binding(),
            }],
        });
        Self {
            pipeline: pipeline(device, &layout),
            bind_group,
            matrix_buffer,
            still: Arc::from([]),
            still_buffer: None,
            moving_buffer: vertex_buffer(device, INITIAL_CAPACITY),
            moving_count: 0,
            depth_view: create_depth_view(device, size),
        }
    }

    /// The nearest occluder in each pixel, as the glyph pass's depth.
    pub fn depth_view(&self) -> &wgpu::TextureView {
        &self.depth_view
    }

    pub fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        self.depth_view = create_depth_view(device, size);
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene,
        [width, height]: [u32; 2],
    ) {
        let matrix = scene.camera.view_projection(width, height);
        let matrix = matrix.to_cols_array_2d();
        queue.write_buffer(&self.matrix_buffer, 0, bytemuck::bytes_of(&matrix));
        if !Arc::ptr_eq(&self.still, scene.still_occluders()) {
            self.upload_still(device, scene.still_occluders());
        }
        self.upload_moving(device, queue, scene.occluders());
    }

    fn upload_still(&mut self, device: &wgpu::Device, still: &Arc<[Occluder]>) {
        self.still = still.clone();
        self.still_buffer = (!still.is_empty()).then(|| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("still occluders"),
                contents: bytemuck::cast_slice(&corners(still)),
                usage: wgpu::BufferUsages::VERTEX,
            })
        });
    }

    fn upload_moving(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        moving: &[Occluder],
    ) {
        let corners = corners(moving);
        let bytes: &[u8] = bytemuck::cast_slice(&corners);
        if bytes.len() as u64 > self.moving_buffer.size() {
            self.moving_buffer =
                vertex_buffer(device, moving.len().next_power_of_two());
        }
        queue.write_buffer(&self.moving_buffer, 0, bytes);
        self.moving_count = moving.len() as u32;
    }

    /// Clears the depth texture and draws every occluder into it.
    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("occluders"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        if let Some(buffer) = &self.still_buffer {
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..self.still.len() as u32 * 3, 0..1);
        }
        if self.moving_count > 0 {
            pass.set_vertex_buffer(0, self.moving_buffer.slice(..));
            pass.draw(0..self.moving_count * 3, 0..1);
        }
    }
}

fn corners(occluders: &[Occluder]) -> Vec<Corners> {
    occluders
        .iter()
        .map(|triangle| triangle.map(|corner| corner.to_array()))
        .collect()
}

fn vertex_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("moving occluders"),
        size: (capacity * size_of::<Corners>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn create_depth_view(device: &wgpu::Device, size: [u32; 2]) -> wgpu::TextureView {
    let usage =
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    let texture =
        create_texture(device, "occluder depth", size, DEPTH_FORMAT, usage, &[]);
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("occluders"),
        entries: &[layout_entry(
            0,
            wgpu::ShaderStages::VERTEX,
            uniform_binding(),
        )],
    })
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let shader =
        device.create_shader_module(wgpu::include_wgsl!("shaders/occluder.wgsl"));
    let pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("occluders"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
    let vertex_layout = wgpu::VertexBufferLayout {
        array_stride: size_of::<[f32; 3]>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &VERTEX_ATTRIBUTES,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("occluders"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex_main"),
            compilation_options: Default::default(),
            buffers: &[Some(vertex_layout)],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: None,
        multiview_mask: None,
        cache: None,
    })
}
