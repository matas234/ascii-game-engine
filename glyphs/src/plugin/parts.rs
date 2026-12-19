use std::collections::HashSet;
use std::sync::Arc;

use bevy::ecs::system::SystemParam;
use bevy::gltf::{GltfMaterial, GltfMaterialName};
use bevy::prelude::*;
use glam::Vec3;

use super::models::MaterialsOfMeshes;
use super::places::Places;
use crate::material::{MaterialIndex, Materials};
use crate::model::{MeshError, MeshLibrary, PartMesh, Texture, Tint};

/// Names the glyph material of a `Mesh3d`. Parts of glTF files go by the name that
/// their material has there.
#[derive(Clone, Component, Debug, PartialEq, Eq)]
pub struct GlyphMaterial(pub String);

/// A mesh that is ready to be drawn.
#[derive(Clone, Component, Copy, Debug)]
pub(crate) struct GlyphPart {
    pub thing: Entity,
    pub material: MaterialIndex,
}

/// Marks a mesh that cannot be drawn. The log says why.
#[derive(Clone, Component, Copy, Debug)]
pub struct Undrawable;

#[derive(Debug, thiserror::Error)]
pub enum PartError {
    #[error("no material is called `{name}`; add it to `Materials`")]
    UnknownMaterial { name: String },
    #[error("the mesh cannot be drawn: {0}")]
    Mesh(#[from] MeshError),
}

type NewPart = (
    Entity,
    &'static Mesh3d,
    Option<&'static GlyphMaterial>,
    Option<&'static GltfMaterialName>,
);
type IsNew = (Without<GlyphPart>, Without<Undrawable>);

/// What parts are made from.
#[derive(SystemParam)]
pub(crate) struct Sources<'w> {
    meshes: Res<'w, Assets<Mesh>>,
    images: Res<'w, Assets<Image>>,
    gltf_materials: Res<'w, Assets<GltfMaterial>>,
    of_meshes: Res<'w, MaterialsOfMeshes>,
    materials: Res<'w, Materials>,
}

pub(super) fn find_parts(
    mut commands: Commands,
    new: Query<NewPart, IsNew>,
    places: Places,
    sources: Sources,
    mut library: ResMut<MeshLibrary>,
) {
    for (entity, Mesh3d(handle), own, from_file) in &new {
        let mesh = sources.meshes.get(handle);
        let (Some(mesh), Some(thing)) = (mesh, places.thing_of(entity)) else {
            continue;
        };
        let found =
            sources
                .material(material_name(own, from_file))
                .and_then(|material| {
                    sources.add_to(&mut library, handle.id(), mesh)?;
                    Ok(GlyphPart { thing, material })
                });
        let mut entity = commands.entity(entity);
        if let Err(error) = &found {
            error!("{error}");
            entity.insert(Undrawable);
        }
        if let Ok(part) = found {
            entity.insert(part);
        }
    }
}

/// The name of a part's glyph material: its own, or the one in its glTF file.
pub fn material_name<'a>(
    own: Option<&'a GlyphMaterial>,
    from_file: Option<&'a GltfMaterialName>,
) -> &'a str {
    let name = own.map(|material| material.0.as_str());
    name.or(from_file.map(|material| without_copy_suffix(&material.0)))
        .unwrap_or("default")
}

/// Frees meshes once nothing is drawn with them.
pub(super) fn forget_meshes(
    mut gone: RemovedComponents<GlyphPart>,
    parts: Query<&Mesh3d, With<GlyphPart>>,
    mut library: ResMut<MeshLibrary>,
) {
    if gone.read().count() == 0 {
        return;
    }
    let used: HashSet<_> = parts.iter().map(|Mesh3d(mesh)| mesh.id()).collect();
    library.keep_only(&used);
}

impl Sources<'_> {
    fn material(&self, name: &str) -> Result<MaterialIndex, PartError> {
        let index = self.materials.index_of(name);
        index.ok_or_else(|| PartError::UnknownMaterial {
            name: name.to_owned(),
        })
    }

    fn add_to(
        &self,
        library: &mut MeshLibrary,
        id: AssetId<Mesh>,
        mesh: &Mesh,
    ) -> Result<(), MeshError> {
        if !library.contains(id) {
            library.insert(id, PartMesh::new(mesh, self.tint(id))?);
        }
        Ok(())
    }

    /// `None` until the mesh is loaded.
    pub fn part_mesh(&self, id: AssetId<Mesh>) -> Option<Result<PartMesh, MeshError>> {
        let mesh = self.meshes.get(id)?;
        Some(PartMesh::new(mesh, self.tint(id)))
    }

    fn tint(&self, mesh: AssetId<Mesh>) -> Tint {
        let material = self.of_meshes.get(mesh);
        let Some(material) = material.and_then(|it| self.gltf_materials.get(it)) else {
            return Tint::default();
        };
        let image = material.base_color_texture.as_ref();
        Tint {
            colour: Vec3::from_array(
                material.base_color.to_linear().to_f32_array_no_alpha(),
            ),
            texture: image
                .and_then(|image| self.images.get(image))
                .and_then(texture_of)
                .map(Arc::new),
        }
    }
}

/// `None` for a format that has no 8-bit colours, which glTF files do not hold.
fn texture_of(image: &Image) -> Option<Texture> {
    let size = [image.width(), image.height()];
    let picture = image.clone().try_into_dynamic().ok()?.into_rgb8();
    let texels = picture.pixels().map(|pixel| pixel.0).collect();
    Texture::new(size, texels).ok()
}

/// Blender names copies `Name.001`; they are the same material.
fn without_copy_suffix(name: &str) -> &str {
    let is_copy = |suffix: &str| {
        suffix.len() == 3 && suffix.bytes().all(|byte| byte.is_ascii_digit())
    };
    match name.rsplit_once('.') {
        Some((base, suffix)) if is_copy(suffix) => base,
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_of_a_material_share_its_name() {
        assert_eq!(without_copy_suffix("Steel.001"), "Steel");
        assert_eq!(without_copy_suffix("Steel.01"), "Steel.01");
        assert_eq!(without_copy_suffix("Steel.old"), "Steel.old");
    }
}
