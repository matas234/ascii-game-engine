use bevy::gltf::Gltf;
use bevy::prelude::*;

/// The models that come and go with the places. They stay loaded.
#[derive(Resource)]
pub struct Models {
    pub knight: Handle<Gltf>,
    pub dragon: Handle<Gltf>,
    pub fox: Handle<Gltf>,
    pub crates: Handle<Gltf>,
    pub barrels: Handle<Gltf>,
}

impl FromWorld for Models {
    fn from_world(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        Self {
            knight: server.load("models/knight.blend"),
            dragon: server.load("models/dragon.blend"),
            fox: server.load("models/fox.glb"),
            crates: server.load("models/crate.blend"),
            barrels: server.load("models/barrel.blend"),
        }
    }
}

impl Models {
    pub fn all(&self) -> [&Handle<Gltf>; 5] {
        [
            &self.knight,
            &self.dragon,
            &self.fox,
            &self.crates,
            &self.barrels,
        ]
    }
}
