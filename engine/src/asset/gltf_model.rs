use glam::{Mat3, Mat4};

use super::gltf_mesh::mesh_parts;
use super::gltf_rig::{SkinRig, skin_rig};
use super::{AssetError, GltfFile, Model, Part};

/// Merges meshes into one model, one part per material and texture.
#[derive(Default)]
pub struct ModelBuilder {
    parts: Vec<Part>,
    skin: Option<(usize, SkinRig)>,
}

impl ModelBuilder {
    /// Adds a mesh, baking `matrix` into its vertices. A skinned mesh is
    /// placed by its joints and not baked.
    pub fn add(
        &mut self,
        file: &GltfFile,
        mesh: gltf::Mesh,
        skin: Option<gltf::Skin>,
        matrix: Mat4,
    ) -> Result<(), AssetError> {
        let joints = match skin {
            Some(skin) => self.skin_joints(file, skin)?,
            None => Vec::new(),
        };
        let skinned = !joints.is_empty();
        for mut part in mesh_parts(file, mesh, &joints)? {
            if !skinned {
                bake(&mut part, matrix);
            }
            self.merge(part);
        }
        Ok(())
    }

    pub fn finish(self) -> Result<Model, AssetError> {
        let rig = self.skin.map(|(_, skin)| skin.rig);
        let mut parts = self.parts;
        parts.sort_by(|a, b| a.material.cmp(&b.material));
        Ok(Model::new(parts, rig)?)
    }

    fn skin_joints(
        &mut self,
        file: &GltfFile,
        skin: gltf::Skin,
    ) -> Result<Vec<u8>, AssetError> {
        let index = skin.index();
        if let Some((known, built)) = &self.skin {
            return match *known == index {
                true => Ok(built.joints.clone()),
                false => Err(AssetError::MultipleSkins),
            };
        }
        let built = skin_rig(file, skin)?;
        let joints = built.joints.clone();
        self.skin = Some((index, built));
        Ok(joints)
    }

    fn merge(&mut self, part: Part) {
        let mut parts = self.parts.iter_mut();
        let Some(existing) = parts.find(|other| other.looks_like(&part)) else {
            self.parts.push(part);
            return;
        };
        let offset = existing.vertices.len() as u32;
        existing.vertices.extend(part.vertices);
        existing
            .indices
            .extend(part.indices.iter().map(|index| index + offset));
    }
}

/// Moves vertices by `matrix`. Normals use the inverse transpose, so they stay
/// square to the surface under uneven scale, and a mirror flips the winding.
pub fn bake(part: &mut Part, matrix: Mat4) {
    let normal_matrix = Mat3::from_mat4(matrix).inverse().transpose();
    for vertex in &mut part.vertices {
        vertex.position = matrix.transform_point3(vertex.position);
        let normal = normal_matrix * vertex.normal;
        vertex.normal = normal.try_normalize().unwrap_or(vertex.normal);
    }
    if matrix.determinant() < 0.0 {
        let (triangles, _) = part.indices.as_chunks_mut::<3>();
        triangles
            .iter_mut()
            .for_each(|triangle| triangle.swap(1, 2));
    }
}
