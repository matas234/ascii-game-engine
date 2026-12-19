use std::collections::BTreeMap;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Keeps a thing where it was left when its level comes back, or away if it was gone.
/// Its `Name` has to differ from all others in the level. Spawn it below a level.
#[derive(Clone, Component, Copy, Debug, Default)]
#[require(Transform)]
pub struct Remembered;

/// What became of the `Remembered` things of a level. It sits beside the `GlyphLevel`
/// and stays up to date. Keep a copy, in a saved game too, and spawn the level with it
/// to put everything back. It leaves out speeds and animations.
#[derive(Clone, Component, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LevelMemory(BTreeMap<String, Fate>);

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Fate {
    /// Here, as seen from its parent.
    At {
        position: [f32; 3],
        rotation: [f32; 4],
        scale: [f32; 3],
    },
    Gone,
}

/// Finds the memory of the level that a thing is in.
#[derive(SystemParam)]
struct Memories<'w, 's> {
    parents: Query<'w, 's, &'static ChildOf>,
    levels: Query<'w, 's, &'static mut LevelMemory>,
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(recall)
        .add_observer(note_the_gone)
        .add_systems(FixedLast, note_the_moved);
}

impl From<&Transform> for Fate {
    fn from(place: &Transform) -> Self {
        Self::At {
            position: place.translation.to_array(),
            rotation: place.rotation.to_array(),
            scale: place.scale.to_array(),
        }
    }
}

impl Memories<'_, '_> {
    fn around(&mut self, thing: Entity) -> Option<Mut<'_, LevelMemory>> {
        let mut above = self.parents.iter_ancestors(thing);
        let level = above.find(|&at| self.levels.contains(at))?;
        self.levels.get_mut(level).ok()
    }

    fn note(&mut self, thing: Entity, name: &Name, fate: Fate) {
        if let Some(mut memory) = self.around(thing) {
            memory.0.insert(name.to_string(), fate);
        }
    }
}

/// Runs as soon as a thing is there, so its body is made where it belongs.
fn recall(
    added: On<Add<Remembered>>,
    mut things: Query<(&Name, &mut Transform)>,
    mut memories: Memories,
    mut commands: Commands,
) {
    let thing = added.entity;
    let Ok((name, mut place)) = things.get_mut(thing) else {
        return;
    };
    let memory = memories.around(thing);
    let fate = memory.and_then(|memory| memory.0.get(name.as_str()).copied());
    match fate {
        None => {}
        Some(Fate::Gone) => commands.entity(thing).despawn(),
        Some(Fate::At {
            position,
            rotation,
            scale,
        }) => {
            *place = Transform {
                translation: position.into(),
                rotation: Quat::from_array(rotation),
                scale: scale.into(),
            }
        }
    }
}

type HasMoved = (With<Remembered>, Changed<Transform>);

fn note_the_moved(
    moved: Query<(Entity, &Name, &Transform), HasMoved>,
    mut memories: Memories,
) {
    for (thing, name, place) in &moved {
        memories.note(thing, name, place.into());
    }
}

fn note_the_gone(
    removed: On<Remove<Remembered>>,
    names: Query<&Name>,
    mut memories: Memories,
) {
    if let Ok(name) = names.get(removed.entity) {
        memories.note(removed.entity, name, Fate::Gone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> App {
        let mut app = App::new();
        app.add_plugins(plugin);
        app
    }

    fn add_level(app: &mut App, memory: LevelMemory) -> [Entity; 3] {
        let world = app.world_mut();
        let level = world.spawn((Transform::default(), memory)).id();
        let things = ["crate", "post"].map(|name| {
            let place = Transform::from_xyz(1.0, 2.0, 3.0);
            let thing = (Name::new(name), Remembered, place, ChildOf(level));
            world.spawn(thing).id()
        });
        world.flush();
        [level, things[0], things[1]]
    }

    fn memory_of(app: &App, level: Entity) -> LevelMemory {
        app.world().get::<LevelMemory>(level).unwrap().clone()
    }

    /// Moves the crate and removes the post.
    fn after_a_visit() -> (LevelMemory, Transform) {
        let mut app = world();
        let [level, chest, post] = add_level(&mut app, LevelMemory::default());
        let place = Transform {
            translation: vec3(4.0, 5.0, 0.1),
            rotation: Quat::from_rotation_z(0.3),
            scale: Vec3::splat(2.0),
        };
        app.world_mut().entity_mut(chest).insert(place);
        app.world_mut().despawn(post);
        app.world_mut().run_schedule(FixedLast);
        (memory_of(&app, level), place)
    }

    #[test]
    fn a_level_comes_back_as_it_was_left() {
        let (memory, place) = after_a_visit();
        let saved = serde_json::to_string(&memory).unwrap();
        let memory: LevelMemory = serde_json::from_str(&saved).unwrap();
        // A second visit must not make the post return on the third.
        for _ in 0..3 {
            let mut app = world();
            let [level, chest, post] = add_level(&mut app, memory.clone());
            app.world_mut().run_schedule(FixedLast);
            assert_eq!(app.world().get::<Transform>(chest), Some(&place));
            assert!(app.world().get_entity(post).is_err());
            assert_eq!(memory_of(&app, level), memory);
        }
    }

    #[test]
    fn a_memory_ignores_what_it_does_not_know() {
        let (memory, _) = after_a_visit();
        let mut app = world();
        let [level, ..] = add_level(&mut app, memory);
        let place = Transform::from_xyz(7.0, 0.0, 0.0);
        let lamp = (Name::new("lamp"), Remembered, place, ChildOf(level));
        let lamp = app.world_mut().spawn(lamp).id();
        app.world_mut().flush();
        assert_eq!(app.world().get::<Transform>(lamp), Some(&place));
    }
}
