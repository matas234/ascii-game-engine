use bevy::ecs::system::SystemParam;
use bevy::gltf::GltfMaterialName;
use bevy::prelude::*;
use glam::Affine3A;

use crate::model::{PartMesh, Vertex};
use crate::plugin::{GlyphMaterial, Places, Sources, material_name};
use crate::scene::Root;

/// Finds the faces of a level that have a material, such as those where grass grows.
#[derive(SystemParam)]
pub struct Faces<'w, 's> {
    children: Query<'w, 's, &'static Children>,
    parts: Query<'w, 's, Part>,
    places: Places<'w, 's>,
    sources: Sources<'w>,
}

type Part = (
    &'static Mesh3d,
    Option<&'static GlyphMaterial>,
    Option<&'static GltfMaterialName>,
);

impl Faces<'_, '_> {
    /// Roots spread over the faces below `level` that use `material`. They count from
    /// the level.
    pub fn roots_on(
        &self,
        level: Entity,
        material: &str,
        per_square_metre: f32,
        seed: u64,
    ) -> Vec<Root> {
        let below = self.children.iter_descendants(level);
        let meshes = below.filter_map(|entity| {
            let mesh = self.mesh_with(entity, material)?;
            Some((mesh, self.places.within(entity, level)))
        });
        let triangles = meshes.flat_map(|(mesh, place)| triangles(&mesh, place));
        Root::on_triangles(triangles, per_square_metre, seed)
    }

    /// `None` if the entity has no mesh with the material that can be drawn.
    fn mesh_with(&self, entity: Entity, material: &str) -> Option<PartMesh> {
        let (Mesh3d(mesh), own, from_file) = self.parts.get(entity).ok()?;
        if material_name(own, from_file) != material {
            return None;
        }
        self.sources.part_mesh(mesh.id())?.ok()
    }
}

fn triangles(mesh: &PartMesh, place: Affine3A) -> Vec<[Root; 3]> {
    // Normals on a surface that is stretched turn the other way than the surface.
    let normals = place.matrix3.inverse().transpose();
    let root = |vertex: &Vertex| Root {
        position: place.transform_point3(vertex.position),
        normal: (normals * vertex.normal).normalize_or(Vec3::Z),
        colour: vertex.colour,
    };
    let triangles = mesh.indices.as_chunks::<3>().0.iter();
    triangles
        .map(|corners| corners.map(|corner| root(&mesh.vertices[corner as usize])))
        .collect()
}
