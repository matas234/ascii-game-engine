use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::font_atlas::{ATLAS_COLUMNS, DISTANCE_RANGE, FontAtlas};
use crate::glyph::Glyph;
use crate::gpu::{
    ADDITIVE_BLENDING, layout_entry, linear_sampler, sampler_binding, texture_binding,
};
use crate::scene::Scene;

pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const EMISSIVE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const FONT: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
const INITIAL_INSTANCE_CAPACITY: usize = 1024;
const QUAD_VERTEX_COUNT: u32 = 6;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_projection: [[f32; 4]; 4],
    cell_world_size: [f32; 2],
    cell_uv_size: [f32; 2],
    anchor: [f32; 2],
    atlas_columns: u32,
    distance_range: f32,
    character_box: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GlyphInstance {
    position: [f32; 3],
    scale: f32,
    colour: [f32; 4],
    glow_colour: [f32; 4],
    background: [f32; 4],
    rotation: f32,
    glyph_index: u32,
    glow: f32,
    padding: f32,
}

const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
    0 => Float32x3,
    1 => Float32,
    2 => Float32x4,
    3 => Float32x4,
    4 => Float32x4,
    5 => Float32,
    6 => Uint32,
    7 => Float32,
];

/// Draws the scene's glyphs into the colour and emissive targets.
pub struct GlyphPass {
    atlas: FontAtlas,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    globals_buffer: wgpu::Buffer,
    instance_buffer: wgpu::Buffer,
    instances: Vec<GlyphInstance>,
}

impl GlyphPass {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_format: wgpu::TextureFormat,
    ) -> Self {
        let atlas = FontAtlas::build(FONT);
        let atlas_view = upload_atlas(device, queue, &atlas);
        let globals_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glyph globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = bind_group_layout(device);
        let bind_group = bind_group(device, &layout, &globals_buffer, &atlas_view);
        Self {
            atlas,
            pipeline: pipeline(device, &layout, surface_format),
            bind_group,
            globals_buffer,
            instance_buffer: instance_buffer(device, INITIAL_INSTANCE_CAPACITY),
            instances: Vec::with_capacity(INITIAL_INSTANCE_CAPACITY),
        }
    }

    pub fn character_width(&self) -> f32 {
        self.atlas.character_width
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene,
    ) {
        let atlas = &self.atlas;
        self.instances.clear();
        let instances = scene.glyphs().iter().map(|glyph| to_instance(atlas, glyph));
        self.instances.extend(instances);
        let needed = size_of_val(self.instances.as_slice()) as u64;
        if needed > self.instance_buffer.size() {
            self.instance_buffer =
                instance_buffer(device, self.instances.len().next_power_of_two());
        }
        queue.write_buffer(
            &self.instance_buffer,
            0,
            bytemuck::cast_slice(&self.instances),
        );
    }

    pub fn write_globals(&self, queue: &wgpu::Queue, scene: &Scene, size: [u32; 2]) {
        let globals = globals(&self.atlas, scene, size);
        queue.write_buffer(&self.globals_buffer, 0, bytemuck::bytes_of(&globals));
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.instance_buffer.slice(..));
        pass.draw(0..QUAD_VERTEX_COUNT, 0..self.instances.len() as u32);
    }
}

fn to_instance(atlas: &FontAtlas, glyph: &Glyph) -> GlyphInstance {
    GlyphInstance {
        position: glyph.position.to_array(),
        scale: glyph.scale,
        colour: glyph.colour.to_array(),
        glow_colour: glyph.glow_colour.extend(0.0).to_array(),
        background: glyph.background.to_array(),
        rotation: glyph.rotation,
        glyph_index: atlas.index_of(glyph.character),
        glow: glyph.glow,
        padding: 0.0,
    }
}

fn globals(atlas: &FontAtlas, scene: &Scene, [width, height]: [u32; 2]) -> Globals {
    let [cell_width, cell_height] = atlas.cell_texels.map(|texels| texels as f32);
    let range = DISTANCE_RANGE as f32;
    Globals {
        view_projection: scene
            .camera
            .view_projection(width, height)
            .to_cols_array_2d(),
        cell_world_size: atlas.cell_world_size(),
        cell_uv_size: [
            cell_width / atlas.width as f32,
            cell_height / atlas.height as f32,
        ],
        anchor: atlas.anchor(),
        atlas_columns: ATLAS_COLUMNS,
        distance_range: range,
        character_box: atlas.character_box(),
    }
}

fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("glyph instances"),
        size: (capacity * size_of::<GlyphInstance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn upload_atlas(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    atlas: &FontAtlas,
) -> wgpu::TextureView {
    let descriptor = wgpu::TextureDescriptor {
        label: Some("font atlas"),
        size: wgpu::Extent3d {
            width: atlas.width,
            height: atlas.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    };
    let order = wgpu::util::TextureDataOrder::LayerMajor;
    let texture =
        device.create_texture_with_data(queue, &descriptor, order, &atlas.pixels);
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let stages = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("glyphs"),
        entries: &[
            layout_entry(0, stages, uniform_binding()),
            layout_entry(1, wgpu::ShaderStages::FRAGMENT, texture_binding()),
            layout_entry(2, wgpu::ShaderStages::FRAGMENT, sampler_binding()),
        ],
    })
}

fn uniform_binding() -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

fn bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    globals_buffer: &wgpu::Buffer,
    atlas_view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    let sampler = linear_sampler(device);
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("glyphs"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: globals_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(atlas_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    })
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    surface_format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::include_wgsl!("shaders/glyph.wgsl"));
    let pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("glyphs"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
    let instance_layout = wgpu::VertexBufferLayout {
        array_stride: size_of::<GlyphInstance>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &INSTANCE_ATTRIBUTES,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("glyphs"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex_main"),
            compilation_options: Default::default(),
            buffers: &[Some(instance_layout)],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(depth_state()),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fragment_main"),
            compilation_options: Default::default(),
            targets: &colour_targets(surface_format),
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn depth_state() -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(true),
        depth_compare: Some(wgpu::CompareFunction::LessEqual),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    }
}

fn colour_targets(
    surface_format: wgpu::TextureFormat,
) -> [Option<wgpu::ColorTargetState>; 2] {
    [
        Some(wgpu::ColorTargetState {
            format: surface_format,
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        }),
        Some(wgpu::ColorTargetState {
            format: EMISSIVE_FORMAT,
            blend: Some(ADDITIVE_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        }),
    ]
}
