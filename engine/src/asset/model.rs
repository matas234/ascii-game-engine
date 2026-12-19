use glam::{Vec2, Vec3};

use std::path::Path;
use std::sync::Arc;

use super::bounds::Bounds;
use super::gltf_model::ModelBuilder;
use super::rig::Rig;
use super::{AssetError, GltfFile, Texture, load_gltf_path};

/// Triangles grouped by material, and the skeleton that moves them if there is
/// one. Clones share both, so they cost nothing.
#[derive(Clone, Debug)]
pub struct Model(Arc<Contents>);

#[derive(Debug)]
struct Contents {
    parts: Vec<Part>,
    rig: Option<Rig>,
    bounds: Bounds,
}

/// The same for all clones of a model, as long as one of them exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ModelKey(usize);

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
        parts.iter().try_for_each(|part| part.check(joint_count))?;
        let bounds = Bounds::around(&parts, rig.is_some());
        Ok(Self(Arc::new(Contents { parts, rig, bounds })))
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
        &self.0.parts
    }

    pub fn rig(&self) -> Option<&Rig> {
        self.0.rig.as_ref()
    }

    pub(crate) fn material_names(&self) -> impl Iterator<Item = &str> {
        self.parts().iter().map(|part| part.material.as_str())
    }

    pub(crate) fn bounds(&self) -> Bounds {
        self.0.bounds
    }

    pub(crate) fn key(&self) -> ModelKey {
        ModelKey(Arc::as_ptr(&self.0).addr())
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
