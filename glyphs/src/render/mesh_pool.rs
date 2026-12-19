use std::collections::HashMap;
use std::ops::Range;

use bevy::asset::AssetId;
use bevy::mesh::Mesh;
use bytemuck::{Pod, Zeroable};

use super::frame_scene::Draw;
use super::gpu::Gpu;
use super::pooled_buffer::PooledBuffer;
use crate::model::{MeshLibrary, PartMesh, Vertex};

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

/// Every mesh's triangles in one pair of buffers, so drawing never rebinds them.
pub(crate) struct MeshPool {
    vertices: PooledBuffer<PackedVertex>,
    indices: PooledBuffer<u32>,
    meshes: HashMap<AssetId<Mesh>, PooledMesh>,
}

/// Where a mesh's triangles are in the shared buffers.
struct PooledMesh {
    vertices: Range<u32>,
    indices: Range<u32>,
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

    /// Uploads new meshes and makes room where others are gone.
    pub fn update(&mut self, gpu: &Gpu, library: &MeshLibrary) {
        let gone = self.meshes.extract_if(|&id, _| !library.contains(id));
        for (_, mesh) in gone {
            self.vertices.remove(mesh.vertices);
            self.indices.remove(mesh.indices);
        }
        for (id, mesh) in library.iter() {
            if !self.meshes.contains_key(&id) {
                self.add(gpu, id, mesh);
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
        let Some(mesh) = self.meshes.get(&draw.mesh) else {
            return;
        };
        let item = draw.item..draw.item + 1;
        pass.draw_indexed(mesh.indices.clone(), mesh.vertices.start as i32, item);
    }

    fn add(&mut self, gpu: &Gpu, id: AssetId<Mesh>, mesh: &PartMesh) {
        let vertices: Vec<PackedVertex> = mesh.vertices.iter().map(packed).collect();
        let pooled = PooledMesh {
            vertices: self.vertices.add(gpu, &vertices),
            indices: self.indices.add(gpu, &mesh.indices),
        };
        self.meshes.insert(id, pooled);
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
