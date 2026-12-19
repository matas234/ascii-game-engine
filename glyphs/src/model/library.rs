use std::collections::{HashMap, HashSet};

use bevy::asset::AssetId;
use bevy::mesh::Mesh;
use bevy::prelude::Resource;

use super::PartMesh;

/// Every mesh that something is drawn with.
#[derive(Default, Resource)]
pub(crate) struct MeshLibrary {
    meshes: HashMap<AssetId<Mesh>, PartMesh>,
    changes: u64,
}

impl MeshLibrary {
    pub fn insert(&mut self, id: AssetId<Mesh>, mesh: PartMesh) {
        self.changes += 1;
        self.meshes.insert(id, mesh);
    }

    pub fn get(&self, id: AssetId<Mesh>) -> Option<&PartMesh> {
        self.meshes.get(&id)
    }

    pub fn contains(&self, id: AssetId<Mesh>) -> bool {
        self.meshes.contains_key(&id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (AssetId<Mesh>, &PartMesh)> {
        self.meshes.iter().map(|(&id, mesh)| (id, mesh))
    }

    /// Grows whenever a mesh comes or goes.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    pub fn keep_only(&mut self, used: &HashSet<AssetId<Mesh>>) {
        let before = self.meshes.len();
        self.meshes.retain(|id, _| used.contains(id));
        if self.meshes.len() < before {
            self.changes += 1;
        }
    }
}
