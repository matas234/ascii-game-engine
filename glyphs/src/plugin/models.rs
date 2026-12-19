use std::collections::HashMap;

use bevy::gltf::{Gltf, GltfMaterial, GltfMesh};
use bevy::prelude::*;
use bevy::world_serialization::WorldAssetRoot;

use crate::scene::GridRole;

/// Draws a glTF file, as a thing that moves unless it is given another `GridRole`.
/// Export it with z up.
#[derive(Clone, Component, Debug)]
#[require(GridRole = GridRole::Actor)]
pub struct GlyphModel(pub Handle<Gltf>);

/// The material of each mesh from a glTF file. Bevy puts only its name on what it
/// spawns, without the colour and the texture.
#[derive(Default, Resource)]
pub(super) struct MaterialsOfMeshes(HashMap<AssetId<Mesh>, Handle<GltfMaterial>>);

impl MaterialsOfMeshes {
    pub fn get(&self, mesh: AssetId<Mesh>) -> Option<&Handle<GltfMaterial>> {
        self.0.get(&mesh)
    }

    fn learn(&mut self, mesh: &GltfMesh) {
        let parts = mesh.primitives.iter();
        let known = parts.filter_map(|part| {
            let material = part.material.clone()?;
            Some((part.mesh.id(), material))
        });
        self.0.extend(known);
    }
}

pub(super) fn spawn_models(
    mut commands: Commands,
    waiting: Query<(Entity, &GlyphModel), Without<WorldAssetRoot>>,
    server: Res<AssetServer>,
    files: Res<Assets<Gltf>>,
    meshes: Res<Assets<GltfMesh>>,
    mut materials: ResMut<MaterialsOfMeshes>,
) {
    for (entity, GlyphModel(handle)) in &waiting {
        let file = files.get(handle);
        let Some(file) = file.filter(|_| server.is_loaded_with_dependencies(handle))
        else {
            continue;
        };
        file.meshes
            .iter()
            .filter_map(|mesh| meshes.get(mesh))
            .for_each(|mesh| materials.learn(mesh));
        let scene = file.default_scene.as_ref().or(file.scenes.first());
        if let Some(scene) = scene {
            commands
                .entity(entity)
                .insert(WorldAssetRoot(scene.clone()));
        }
    }
}
