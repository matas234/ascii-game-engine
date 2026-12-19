use std::collections::HashMap;
use std::ops::Range;

use bytemuck::{Pod, Zeroable};

use super::frame_scene::Draw;
use super::gpu::Gpu;
use crate::asset::{Model, Part, Vertex};
use crate::scene::ModelId;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PackedVertex {
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    colour: [f32; 4],
    joints: [u8; 4],
    weights: [u8; 4],
}

const ATTRIBUTES: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    0 => Float32x3,
    1 => Float32x3,
    2 => Float32x2,
    3 => Float32x4,
    4 => Uint8x4,
    5 => Unorm8x4,
];

pub(crate) const VERTEX_LAYOUT: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: size_of::<PackedVertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &ATTRIBUTES,
};

/// Where a part's triangles are in the shared buffers.
#[derive(Clone, Debug)]
pub(crate) struct PartRange {
    pub indices: Range<u32>,
    pub first_vertex: i32,
}

/// Every model's triangles in one pair of buffers, so drawing never rebinds them.
pub(crate) struct MeshPool {
    vertices: Vec<PackedVertex>,
    indices: Vec<u32>,
    parts: HashMap<ModelId, Vec<PartRange>>,
    buffers: Option<MeshBuffers>,
}

pub(crate) struct MeshBuffers {
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
}

impl MeshBuffers {
    pub fn bind(&self, pass: &mut wgpu::RenderPass) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
    }
}

impl MeshPool {
    pub fn new() -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            parts: HashMap::new(),
            buffers: None,
        }
    }

    /// Adds a model the first time it is seen.
    pub fn add(&mut self, id: ModelId, model: &Model) {
        if self.parts.contains_key(&id) {
            return;
        }
        let parts = model.parts().iter().map(|part| self.append(part)).collect();
        self.parts.insert(id, parts);
        self.buffers = None;
    }

    /// Draws one part. The shader finds its item through the instance index.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, draw: &Draw) {
        let parts = self.parts.get(&draw.model);
        if let Some(part) = parts.and_then(|parts| parts.get(draw.part)) {
            let item = draw.item..draw.item + 1;
            pass.draw_indexed(part.indices.clone(), part.first_vertex, item);
        }
    }

    /// The shared buffers, if every model added so far is in them.
    pub fn uploaded(&self) -> Option<&MeshBuffers> {
        self.buffers.as_ref()
    }

    /// Uploads whatever was added since the last call.
    pub fn upload(&mut self, gpu: &Gpu) {
        self.buffers.get_or_insert_with(|| MeshBuffers {
            vertices: filled_buffer(gpu, &self.vertices, wgpu::BufferUsages::VERTEX),
            indices: filled_buffer(gpu, &self.indices, wgpu::BufferUsages::INDEX),
        });
    }

    fn append(&mut self, part: &Part) -> PartRange {
        let first_vertex = self.vertices.len() as i32;
        let first_index = self.indices.len() as u32;
        self.vertices.extend(part.vertices.iter().map(packed));
        self.indices.extend(&part.indices);
        PartRange {
            indices: first_index..self.indices.len() as u32,
            first_vertex,
        }
    }
}

fn packed(vertex: &Vertex) -> PackedVertex {
    PackedVertex {
        position: vertex.position.to_array(),
        normal: vertex.normal.to_array(),
        uv: vertex.uv.to_array(),
        colour: vertex.colour.extend(1.0).to_array(),
        joints: vertex.joints,
        weights: vertex.weights,
    }
}

pub(super) fn filled_buffer<T: Pod>(
    gpu: &Gpu,
    contents: &[T],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    let bytes: &[u8] = bytemuck::cast_slice(contents);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("meshes"),
        size: bytes.len().max(size_of::<PackedVertex>()) as u64,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    gpu.queue.write_buffer(&buffer, 0, bytes);
    buffer
}
