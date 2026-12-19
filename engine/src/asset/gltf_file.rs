use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use glam::Mat4;

use super::gltf_texture::{image_of, read_textures};
use super::{AssetError, Texture, axes};

/// A parsed glTF file with its buffers and every node's transform in Blender
/// axes.
pub struct GltfFile {
    pub document: gltf::Document,
    buffers: Vec<gltf::buffer::Data>,
    textures: Vec<Option<Arc<Texture>>>,
    parents: Vec<Option<usize>>,
    locals: Vec<Mat4>,
    worlds: Vec<Mat4>,
}

impl GltfFile {
    pub fn open(path: &Path) -> Result<Self, AssetError> {
        let gltf::Gltf { document, blob } = gltf::Gltf::open(path)?;
        let base = path.parent().unwrap_or(Path::new("."));
        let buffers = gltf::import_buffers(&document, Some(base), blob)?;
        let textures = read_textures(&document, base, &buffers)?;
        let parents = parent_table(&document);
        let locals = local_table(&document);
        let worlds = world_table(&document, &parents, &locals);
        Ok(Self {
            document,
            buffers,
            textures,
            parents,
            locals,
            worlds,
        })
    }

    pub fn buffer(&self, buffer: gltf::Buffer) -> Option<&[u8]> {
        self.buffers.get(buffer.index()).map(|data| &data.0[..])
    }

    /// The picture that colours a material.
    pub fn texture(&self, material: &gltf::Material) -> Option<Arc<Texture>> {
        self.textures.get(image_of(material)?)?.clone()
    }

    pub fn parent(&self, node: usize) -> Option<usize> {
        self.parents.get(node).copied().flatten()
    }

    pub fn local(&self, node: usize) -> Mat4 {
        self.locals.get(node).copied().unwrap_or(Mat4::IDENTITY)
    }

    pub fn world(&self, node: usize) -> Mat4 {
        self.worlds.get(node).copied().unwrap_or(Mat4::IDENTITY)
    }

    /// Every node some skin uses as a joint.
    pub fn joint_nodes(&self) -> HashSet<usize> {
        let skins = self.document.skins();
        skins
            .flat_map(|skin| skin.joints().map(|joint| joint.index()))
            .collect()
    }
}

fn parent_table(document: &gltf::Document) -> Vec<Option<usize>> {
    let mut parents = vec![None; document.nodes().len()];
    for node in document.nodes() {
        for child in node.children() {
            parents[child.index()] = Some(node.index());
        }
    }
    parents
}

fn local_table(document: &gltf::Document) -> Vec<Mat4> {
    let matrix = |node: gltf::Node| {
        axes::matrix(Mat4::from_cols_array_2d(&node.transform().matrix()))
    };
    document.nodes().map(matrix).collect()
}

fn world_table(
    document: &gltf::Document,
    parents: &[Option<usize>],
    locals: &[Mat4],
) -> Vec<Mat4> {
    let mut worlds = vec![Mat4::IDENTITY; locals.len()];
    let mut pending: Vec<_> = document
        .nodes()
        .filter(|node| parents[node.index()].is_none())
        .collect();
    while let Some(node) = pending.pop() {
        let parent = parents[node.index()].map_or(Mat4::IDENTITY, |at| worlds[at]);
        worlds[node.index()] = parent * locals[node.index()];
        pending.extend(node.children());
    }
    worlds
}
