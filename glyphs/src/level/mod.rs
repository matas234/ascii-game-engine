//! Levels: Blender files whose objects and markers become entities below one root.
//! Whatever is below the root goes with it.

mod faces;
mod markers;
mod memory;

use std::collections::HashSet;

use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use crate::scene::GridRole;
pub use faces::Faces;
pub use markers::{Marker, Markers};
pub use memory::{LevelMemory, Remembered};

/// Draws a glTF file as a level. Each object in it becomes a thing of its own, unlike
/// the parts of a `GlyphModel`. A level may be moved, but not turned or scaled.
#[derive(Clone, Component, Debug)]
#[require(Transform, Visibility)]
pub struct GlyphLevel(pub Handle<Gltf>);

/// Everything that a level's file holds is in the world, so a game can add to it.
#[derive(Clone, Copy, Debug, EntityEvent)]
pub struct LevelReady {
    /// The entity with the `GlyphLevel`.
    pub entity: Entity,
}

pub(crate) fn plugin(app: &mut App) {
    app.add_observer(make_things).add_plugins(memory::plugin);
}

fn make_things(
    spawned: On<WorldInstanceReady>,
    levels: Query<(), With<GlyphLevel>>,
    children: Query<&Children>,
    parts: Query<&ChildOf, With<Mesh3d>>,
    mut commands: Commands,
) {
    let level = spawned.entity;
    if !levels.contains(level) {
        return;
    }
    let below = children.iter_descendants(level);
    let objects = below.filter_map(|entity| Some(parts.get(entity).ok()?.parent()));
    let objects: HashSet<Entity> = objects.collect();
    for object in objects {
        commands.entity(object).insert(GridRole::Scenery);
    }
    commands.trigger(LevelReady { entity: level });
}
