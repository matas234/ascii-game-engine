use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};

use super::bindings::{Bindings, Slot};
use super::gpu::Gpu;
use super::growing_buffer::GrowingBuffer;
use super::pipelines::{self, layout};
use super::shader_modules::{GameShader, ShaderError, ShaderModules};
use crate::material::GlyphShader;
use crate::scene::{FIELD_CELLS, FieldKey, Fields, MOST_FIELDS, Stamp, StoredField};

const FIELD_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
// A frame that took very long does not try to catch up on all its steps.
const MOST_STEPS: u32 = 8;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct StampRecord {
    value: [f32; 4],
    position: [f32; 2],
    radius: f32,
    padding: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct StepRecord {
    layer: u32,
    settings: u32,
    stamp_count: u32,
    metres_per_cell: f32,
}

/// Runs the 2D simulations that materials read.
pub(crate) struct FieldPass {
    layers: wgpu::Texture,
    next: wgpu::Texture,
    next_view: wgpu::TextureView,
    layout: Option<wgpu::PipelineLayout>,
    pipelines: HashMap<GlyphShader, FieldPipelines>,
    fields: HashMap<FieldKey, UploadedField>,
}

struct FieldPipelines {
    step: wgpu::ComputePipeline,
    stamp: wgpu::ComputePipeline,
}

struct UploadedField {
    shader: GlyphShader,
    layer: u32,
    steps: u32,
    stamp_count: u32,
    stamps: GrowingBuffer,
    record: GrowingBuffer,
    bindings: Bindings,
    is_new: bool,
}

impl FieldPass {
    pub fn new(gpu: &Gpu) -> Self {
        use wgpu::TextureUsages as Usage;
        let layers = texture(
            gpu,
            MOST_FIELDS,
            Usage::TEXTURE_BINDING | Usage::COPY_DST | Usage::RENDER_ATTACHMENT,
        );
        let next = texture(gpu, 1, Usage::STORAGE_BINDING | Usage::COPY_SRC);
        Self {
            next_view: next.create_view(&wgpu::TextureViewDescriptor::default()),
            layers,
            next,
            layout: None,
            pipelines: HashMap::new(),
            fields: HashMap::new(),
        }
    }

    /// Every field's values, one layer each.
    pub fn layers(&self) -> wgpu::TextureView {
        self.layers.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
    }

    pub fn prepare(
        &mut self,
        gpu: &Gpu,
        modules: &ShaderModules,
        frame: &wgpu::BindGroupLayout,
        fields: &Fields,
        settings: &mut Vec<u32>,
    ) -> Result<(), ShaderError> {
        self.fields
            .retain(|key, _| fields.iter().any(|(other, _)| other == *key));
        for (key, field) in fields.iter() {
            let next = &self.next_view;
            let uploaded = self
                .fields
                .entry(key)
                .or_insert_with(|| UploadedField::new(gpu, field, next));
            uploaded.write(gpu, field, next, settings.len() as u32);
            settings.extend(&field.settings);
            if self.pipelines.contains_key(&field.shader) {
                continue;
            }
            let layout = self.layout.get_or_insert_with(|| {
                layout(&gpu.device, &[frame, &uploaded.bindings.layout])
            });
            let built = FieldPipelines::new(gpu, modules, layout, field)?;
            self.pipelines.insert(field.shader, built);
        }
        Ok(())
    }

    pub fn encode(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
    ) {
        for field in self.fields.values_mut() {
            if std::mem::take(&mut field.is_new) {
                clear(encoder, &self.layers, field.layer);
            }
        }
        for field in self.fields.values() {
            let Some(pipelines) = self.pipelines.get(&field.shader) else {
                continue;
            };
            if field.stamp_count > 0 {
                self.run(encoder, frame, field, &pipelines.stamp);
            }
            (0..field.steps)
                .for_each(|_| self.run(encoder, frame, field, &pipelines.step));
        }
    }

    fn run(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
        field: &UploadedField,
        pipeline: &wgpu::ComputePipeline,
    ) {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("field"),
            timestamp_writes: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(1, &field.bindings.group, &[]);
        pass.dispatch_workgroups(FIELD_CELLS.div_ceil(8), FIELD_CELLS.div_ceil(8), 1);
        drop(pass);
        let mut onto = self.layers.as_image_copy();
        onto.origin.z = field.layer;
        encoder.copy_texture_to_texture(self.next.as_image_copy(), onto, size(1));
    }
}

impl UploadedField {
    fn new(gpu: &Gpu, field: &StoredField, next: &wgpu::TextureView) -> Self {
        use wgpu::BufferUsages as Usage;
        let stamps = GrowingBuffer::new(gpu, "stamps", Usage::STORAGE);
        let record = GrowingBuffer::new(gpu, "field", Usage::UNIFORM);
        Self {
            shader: field.shader,
            layer: field.layer,
            steps: 0,
            stamp_count: 0,
            bindings: bind(gpu, next, &stamps, &record),
            stamps,
            record,
            is_new: true,
        }
    }

    fn write(
        &mut self,
        gpu: &Gpu,
        field: &StoredField,
        next: &wgpu::TextureView,
        settings: u32,
    ) {
        let stamps: Vec<_> = field.stamps.iter().map(stamp_record).collect();
        self.steps = field.pending_steps.min(MOST_STEPS);
        self.stamp_count = stamps.len() as u32;
        let width = field.area.highest.x - field.area.lowest.x;
        self.record.write(
            gpu,
            &[StepRecord {
                layer: field.layer,
                settings,
                stamp_count: self.stamp_count,
                metres_per_cell: width / FIELD_CELLS as f32,
            }],
        );
        if self.stamps.write(gpu, &stamps) {
            self.bindings = bind(gpu, next, &self.stamps, &self.record);
        }
    }
}

impl FieldPipelines {
    fn new(
        gpu: &Gpu,
        modules: &ShaderModules,
        layout: &wgpu::PipelineLayout,
        field: &StoredField,
    ) -> Result<Self, ShaderError> {
        let module = modules.field(GameShader {
            shader: field.shader,
            source: field.shader.source,
            settings: &field.settings_wgsl,
        })?;
        let pipeline = |entry| pipelines::compute(&gpu.device, layout, &module, entry);
        Ok(Self {
            step: pipeline("step_main"),
            stamp: pipeline("stamp_main"),
        })
    }
}

fn bind(
    gpu: &Gpu,
    next: &wgpu::TextureView,
    stamps: &GrowingBuffer,
    record: &GrowingBuffer,
) -> Bindings {
    Bindings::compute(
        &gpu.device,
        "field",
        &[
            Slot::Image(next, FIELD_FORMAT),
            Slot::Storage(&stamps.buffer),
            Slot::Uniform(&record.buffer),
        ],
    )
}

fn stamp_record(stamp: &Stamp) -> StampRecord {
    StampRecord {
        value: stamp.value.to_array(),
        position: stamp.position.to_array(),
        radius: stamp.radius,
        padding: 0.0,
    }
}

fn clear(encoder: &mut wgpu::CommandEncoder, layers: &wgpu::Texture, layer: u32) {
    let view = layers.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_array_layer: layer,
        array_layer_count: Some(1),
        ..Default::default()
    });
    let attachment = wgpu::RenderPassColorAttachment {
        view: &view,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            store: wgpu::StoreOp::Store,
        },
        depth_slice: None,
    };
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("clear field"),
        color_attachments: &[Some(attachment)],
        ..Default::default()
    });
}

fn size(layers: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: FIELD_CELLS,
        height: FIELD_CELLS,
        depth_or_array_layers: layers,
    }
}

fn texture(gpu: &Gpu, layers: u32, usage: wgpu::TextureUsages) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("fields"),
        size: size(layers),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FIELD_FORMAT,
        usage,
        view_formats: &[],
    })
}
