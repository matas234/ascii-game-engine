use std::collections::HashMap;

use bevy::ecs::query::QueryData;
use bevy::gltf::{Gltf, GltfMaterial, GltfMesh};
use bevy::prelude::*;
use bevy::world_serialization::WorldAssetRoot;

use crate::level::GlyphLevel;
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

/// A file that is drawn in one way or the other.
#[derive(QueryData)]
pub(crate) struct Drawn {
    file: AnyOf<(&'static GlyphModel, &'static GlyphLevel)>,
}

impl DrawnItem<'_, '_> {
    pub fn file(&self) -> Option<&Handle<Gltf>> {
        let (model, level) = self.file;
        model.map(|model| &model.0).or(level.map(|level| &level.0))
    }
}

/// Lets go of the materials and their textures once their meshes are gone.
pub(super) fn forget_materials(
    mut changes: MessageReader<AssetEvent<Mesh>>,
    mut materials: ResMut<MaterialsOfMeshes>,
) {
    for change in changes.read() {
        if let AssetEvent::Removed { id } = change {
            materials.0.remove(id);
        }
    }
}

pub(super) fn spawn_models(
    mut commands: Commands,
    waiting: Query<(Entity, Drawn), Without<WorldAssetRoot>>,
    server: Res<AssetServer>,
    files: Res<Assets<Gltf>>,
    meshes: Res<Assets<GltfMesh>>,
    mut materials: ResMut<MaterialsOfMeshes>,
) {
    for (entity, drawn) in &waiting {
        let handle = drawn.file();
        let loaded = handle.filter(|file| server.is_loaded_with_dependencies(*file));
        let Some(file) = loaded.and_then(|file| files.get(file)) else {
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
