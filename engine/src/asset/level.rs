use std::collections::HashMap;
use std::path::Path;

use glam::{Mat4, Vec3};

use super::gltf_model::ModelBuilder;
use super::{AssetError, GltfFile, Model, Properties, load_gltf_path};
use crate::scene::{Transform, uniform_scale};

/// What a file says about a level: its objects, and the named empties that mark places
/// and carry settings.
#[derive(Debug, Default)]
pub(crate) struct LevelFile {
    pub objects: Vec<LevelObject>,
    pub markers: Vec<Marker>,
}

#[derive(Debug)]
pub(crate) struct LevelObject {
    pub name: String,
    pub transform: Transform,
    /// Objects that share a mesh share this.
    pub model: Model,
}

/// A node with no mesh, which is not part of a skeleton.
#[derive(Clone, Debug)]
pub struct Marker {
    pub name: String,
    pub transform: Transform,
    pub properties: Properties,
}

/// Objects share a model when they share a mesh and the same uneven scale.
type MeshShape = (usize, [i32; 3]);

impl Marker {
    pub(crate) fn moved(self, by: Vec3) -> Self {
        Self {
            transform: self.transform.moved(by),
            ..self
        }
    }
}

impl LevelFile {
    pub fn load(path: &Path) -> Result<Self, AssetError> {
        Self::from_file(&GltfFile::open(&load_gltf_path(path)?)?)
    }

    fn from_file(file: &GltfFile) -> Result<Self, AssetError> {
        let skeleton_nodes = skeleton_nodes(file);
        let mut level = Self::default();
        let mut known: HashMap<MeshShape, Model> = HashMap::new();
        for node in file.document.nodes() {
            if node.mesh().is_some() {
                level.add_object(file, &node, &mut known)?;
            } else if !skeleton_nodes.contains(&node.index()) {
                level.markers.push(marker(file, &node));
            }
        }
        Ok(level)
    }

    fn add_object(
        &mut self,
        file: &GltfFile,
        node: &gltf::Node,
        known: &mut HashMap<MeshShape, Model>,
    ) -> Result<(), AssetError> {
        let Some(mesh) = node.mesh() else {
            return Ok(());
        };
        let world = file.world(node.index());
        let (scale, rotation, position) = world.to_scale_rotation_translation();
        let model = model_for(file, node, mesh, uneven_part(scale), known)?;
        let scale = uniform_scale(scale);
        let transform = Transform {
            position,
            rotation,
            scale,
        };
        let name = node_name(node);
        self.objects.push(LevelObject {
            name,
            transform,
            model,
        });
        Ok(())
    }
}

fn model_for(
    file: &GltfFile,
    node: &gltf::Node,
    mesh: gltf::Mesh,
    shape: Vec3,
    known: &mut HashMap<MeshShape, Model>,
) -> Result<Model, AssetError> {
    let key = (mesh.index(), quantised(shape));
    if let Some(model) = known.get(&key) {
        return Ok(model.clone());
    }
    let mut builder = ModelBuilder::default();
    builder.add(file, mesh, node.skin(), Mat4::from_scale(shape))?;
    let model = builder.finish()?;
    known.insert(key, model.clone());
    Ok(model)
}

fn quantised(shape: Vec3) -> [i32; 3] {
    let thousandths = (shape * 1000.0).round();
    [
        thousandths.x as i32,
        thousandths.y as i32,
        thousandths.z as i32,
    ]
}

/// What is left of the scale once its uniform size is taken out. That part is
/// baked into the vertices, since `Transform` scales evenly.
fn uneven_part(scale: Vec3) -> Vec3 {
    scale / uniform_scale(scale)
}

fn marker(file: &GltfFile, node: &gltf::Node) -> Marker {
    Marker {
        name: node_name(node),
        transform: Transform::from_matrix(file.world(node.index())),
        properties: Properties::from_extras(node.extras()),
    }
}

fn node_name(node: &gltf::Node) -> String {
    node.name()
        .map_or_else(|| format!("node{}", node.index()), str::to_string)
}

/// Joints, and the plain nodes that hold a skeleton.
fn skeleton_nodes(file: &GltfFile) -> std::collections::HashSet<usize> {
    let joints = file.joint_nodes();
    let holders = joints.iter().filter_map(|&joint| file.parent(joint));
    holders.chain(joints.iter().copied()).collect()
}
