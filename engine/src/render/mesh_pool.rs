use std::collections::{HashMap, HashSet};
use std::ops::Range;

use bytemuck::{Pod, Zeroable};

use super::frame_scene::Draw;
use super::gpu::Gpu;
use super::pooled_buffer::PooledBuffer;
use crate::asset::{Model, ModelKey, Vertex};
use crate::scene::Models;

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

/// Every model's triangles in one pair of buffers, so drawing never rebinds them.
pub(crate) struct MeshPool {
    vertices: PooledBuffer<PackedVertex>,
    indices: PooledBuffer<u32>,
    meshes: HashMap<ModelKey, Mesh>,
}

/// Where a model's triangles are in the shared buffers.
struct Mesh {
    vertices: Range<u32>,
    indices: Range<u32>,
    parts: Vec<PartRange>,
    /// Keeps the key from being used for another model.
    _model: Model,
}

struct PartRange {
    indices: Range<u32>,
    first_vertex: i32,
}

impl MeshPool {
    pub fn new(gpu: &Gpu) -> Self {
        use wgpu::BufferUsages as Usage;
        Self {
            vertices: PooledBuffer::new(gpu, "vertices", Usage::VERTEX),
            indices: PooledBuffer::new(gpu, "indices", Usage::INDEX),
            meshes: HashMap::new(),
        }
    }

    /// Uploads new models and makes room where others are gone.
    pub fn update(&mut self, gpu: &Gpu, models: &Models) {
        let used: HashSet<ModelKey> =
            models.values().map(|stored| stored.model.key()).collect();
        let gone = self.meshes.extract_if(|key, _| !used.contains(key));
        for (_, mesh) in gone {
            self.vertices.remove(mesh.vertices);
            self.indices.remove(mesh.indices);
        }
        for stored in models.values() {
            if !self.meshes.contains_key(&stored.model.key()) {
                self.add(gpu, &stored.model);
            }
        }
    }

    pub fn bind(&self, pass: &mut wgpu::RenderPass) {
        pass.set_vertex_buffer(0, self.vertices.buffer.slice(..));
        let indices = self.indices.buffer.slice(..);
        pass.set_index_buffer(indices, wgpu::IndexFormat::Uint32);
    }

    /// Draws one part. The shader finds its item through the instance index.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, draw: &Draw) {
        let mesh = self.meshes.get(&draw.model);
        if let Some(part) = mesh.and_then(|mesh| mesh.parts.get(draw.part)) {
            let item = draw.item..draw.item + 1;
            pass.draw_indexed(part.indices.clone(), part.first_vertex, item);
        }
    }

    fn add(&mut self, gpu: &Gpu, model: &Model) {
        let parts = model.parts();
        let all_vertices = parts.iter().flat_map(|part| &part.vertices);
        let vertices: Vec<PackedVertex> = all_vertices.map(packed).collect();
        let indices: Vec<u32> = parts
            .iter()
            .flat_map(|part| part.indices.iter().copied())
            .collect();
        let vertices = self.vertices.add(gpu, &vertices);
        let indices = self.indices.add(gpu, &indices);
        let mut next = (vertices.start, indices.start);
        let parts = parts.iter().map(|part| {
            let (first_vertex, first_index) = next;
            let last_index = first_index + part.indices.len() as u32;
            next = (first_vertex + part.vertices.len() as u32, last_index);
            PartRange {
                indices: first_index..last_index,
                first_vertex: first_vertex as i32,
            }
        });
        let mesh = Mesh {
            parts: parts.collect(),
            vertices,
            indices,
            _model: model.clone(),
        };
        self.meshes.insert(model.key(), mesh);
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
