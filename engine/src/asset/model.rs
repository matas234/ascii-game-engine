use glam::{Vec2, Vec3};

use std::path::Path;
use std::sync::Arc;

use super::gltf_model::ModelBuilder;
use super::rig::Rig;
use super::{AssetError, GltfFile, Texture, load_gltf_path};

/// Triangles grouped by material, and the skeleton that moves them if there is
/// one.
#[derive(Clone, Debug)]
pub struct Model {
    parts: Vec<Part>,
    rig: Option<Rig>,
}

/// The faces of a model that share a material and a texture.
#[derive(Clone, Debug)]
pub struct Part {
    /// The material's name in Blender, without the `.001` of copies.
    pub material: String,
    /// Multiplies the colour of the vertices.
    pub texture: Option<Arc<Texture>>,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    /// Base colour, linear RGB.
    pub colour: Vec3,
    pub joints: [u8; 4],
    /// Out of 255. All zero on a vertex that no joint moves.
    pub weights: [u8; 4],
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ModelError {
    #[error("part `{material}` has an index past its last vertex")]
    IndexOutOfRange { material: String },
    #[error("part `{material}` uses a joint the model does not have")]
    UnknownJoint { material: String },
}

impl Model {
    pub fn new(parts: Vec<Part>, rig: Option<Rig>) -> Result<Self, ModelError> {
        let joint_count = rig.as_ref().map_or(0, |rig| rig.joints().len());
        parts
            .iter()
            .try_for_each(|part| part.check(joint_count))
            .map(|()| Self { parts, rig })
    }

    /// Merges every mesh of a `.blend`, `.glb` or `.gltf` file, with node
    /// transforms baked into the vertices.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, AssetError> {
        let file = GltfFile::open(&load_gltf_path(path.as_ref())?)?;
        let mut builder = ModelBuilder::default();
        for node in file.document.nodes() {
            let Some(mesh) = node.mesh() else { continue };
            builder.add(&file, mesh, node.skin(), file.world(node.index()))?;
        }
        builder.finish()
    }

    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    pub fn rig(&self) -> Option<&Rig> {
        self.rig.as_ref()
    }
}

impl Part {
    pub fn triangles(&self) -> impl Iterator<Item = [Vertex; 3]> {
        let vertex = |&index: &u32| self.vertices[index as usize];
        self.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(move |corners| corners.each_ref().map(vertex))
    }

    /// Whether both can be drawn as one part.
    pub(super) fn looks_like(&self, other: &Self) -> bool {
        let address = |part: &Self| part.texture.as_ref().map(Arc::as_ptr);
        self.material == other.material && address(self) == address(other)
    }

    fn check(&self, joint_count: usize) -> Result<(), ModelError> {
        let in_range = |&index: &u32| (index as usize) < self.vertices.len();
        if !self.indices.iter().all(in_range) {
            let material = self.material.clone();
            return Err(ModelError::IndexOutOfRange { material });
        }
        if !self.vertices.iter().all(|v| v.joints_exist(joint_count)) {
            let material = self.material.clone();
            return Err(ModelError::UnknownJoint { material });
        }
        Ok(())
    }
}

impl Vertex {
    fn joints_exist(&self, joint_count: usize) -> bool {
        self.joints
            .iter()
            .zip(self.weights)
            .all(|(&joint, weight)| weight == 0 || usize::from(joint) < joint_count)
    }
}
