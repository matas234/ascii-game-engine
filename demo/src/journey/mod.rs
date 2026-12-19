//! The places of the demo and the doors between them.

mod builder;
mod chapel;
mod courtyard;
mod curtain;
mod dungeon;
mod place;

use std::collections::HashMap;
use std::sync::Arc;

use bevy::asset::{AssetLoadError, LoadState};
use bevy::gltf::Gltf;
use bevy::prelude::*;
use glyphs::prelude::*;
use glyphs_physics::{Crossing, Way};

use crate::describe;
use crate::hero::{Appear, Hero};
use crate::models::Models;
use crate::steering::Steering;
pub use builder::{LevelBuilder, LevelError};
#[cfg(test)]
pub use chapel::Chapel;
use curtain::Curtain;
pub use curtain::show_curtain;
pub use place::Place;

/// The level that the hero is in. It sits beside the `GlyphLevel`.
#[derive(Component)]
pub struct Here {
    pub place: Place,
    /// Where the hero came in.
    pub entrance: Vec3,
}

/// The zone that leads to the other place.
#[derive(Component)]
struct Door;

/// A level that is not furnished yet.
#[derive(Clone, Component, Copy)]
struct Ahead {
    place: Place,
    /// The marker where the hero will stand.
    entrance: &'static str,
}

/// The way from one place to another.
#[derive(Resource)]
pub struct Journey {
    stage: Stage,
    /// How the hero left each place.
    memories: HashMap<Place, LevelMemory>,
}

enum Stage {
    /// The hero is where they wanted to be.
    Over,
    Loading(Ahead, Handle<Gltf>),
    /// The next level has loaded, and will be furnished once its objects are there.
    Arriving,
}

/// The next place cannot be entered.
#[derive(Debug, Event, thiserror::Error)]
enum Stranded {
    #[error(transparent)]
    Load(#[from] Arc<AssetLoadError>),
    #[error(transparent)]
    Level(#[from] LevelError),
}

/// Begins at the main entrance of `start`.
pub struct JourneyPlugin {
    pub start: Place,
}

impl Plugin for JourneyPlugin {
    fn build(&self, app: &mut App) {
        let start = Ahead {
            place: self.start,
            entrance: self.start.main_entrance(),
        };
        let server = app.world().resource::<AssetServer>();
        let file = server.load(self.start.file());
        app.insert_resource(Curtain::drawn_before(self.start))
            .insert_resource(Journey {
                stage: Stage::Loading(start, file),
                memories: HashMap::new(),
            })
            .add_observer(arrive)
            .add_observer(stay)
            .add_systems(
                FixedUpdate,
                (
                    go_through_doors,
                    hold_the_hero.run_if(is_under_way),
                    curtain::move_curtain,
                )
                    .chain(),
            )
            .add_systems(Update, (enter, show_curtain))
            .add_plugins(chapel::plugin);
    }
}

impl Journey {
    pub fn is_under_way(&self) -> bool {
        !matches!(self.stage, Stage::Over)
    }
}

/// A condition for systems that only run while the hero is in a place.
pub fn is_in(place: Place) -> impl FnMut(Query<&Here>) -> bool + Clone {
    move |here: Query<&Here>| here.iter().any(|here| here.place == place)
}

fn is_under_way(journey: Res<Journey>) -> bool {
    journey.is_under_way()
}

/// The keys that lead through a door would lead back through the next one.
fn hold_the_hero(mut steering: ResMut<Steering>) {
    steering.hold();
}

fn go_through_doors(
    mut crossings: MessageReader<Crossing>,
    doors: Query<(), With<Door>>,
    hero: Single<Entity, With<Hero>>,
    here: Single<&Here>,
    server: Res<AssetServer>,
    mut journey: ResMut<Journey>,
    mut curtain: ResMut<Curtain>,
) {
    let goes_in = |crossing: &Crossing| {
        crossing.thing == *hero
            && crossing.way == Way::In
            && doors.contains(crossing.zone)
    };
    let is_leaving = crossings.read().filter(|it| goes_in(it)).count() > 0;
    if !is_leaving || journey.is_under_way() {
        return;
    }
    let place = here.place.beyond();
    let entrance = builder::DOORSTEP;
    let file = server.load(place.file());
    journey.stage = Stage::Loading(Ahead { place, entrance }, file);
    curtain.leads_to = place;
}

/// Spawns the next level once it has loaded and the picture is dark.
fn enter(
    mut journey: ResMut<Journey>,
    curtain: Res<Curtain>,
    models: Res<Models>,
    server: Res<AssetServer>,
    mut commands: Commands,
) {
    let Stage::Loading(ahead, file) = &journey.stage else {
        return;
    };
    let files = || models.all().into_iter().chain([file]);
    let failure = files().find_map(|file| match server.load_state(file) {
        LoadState::Failed(error) => Some(error),
        _ => None,
    });
    if let Some(error) = failure {
        commands.trigger(Stranded::from(error));
        return;
    }
    let is_loaded = files().all(|file| server.is_loaded_with_dependencies(file));
    if !is_loaded || !curtain.is_drawn() {
        return;
    }
    let memory = journey.memories.get(&ahead.place).cloned();
    let level = GlyphLevel(file.clone());
    commands.spawn((level, *ahead, memory.unwrap_or_default()));
    journey.stage = Stage::Arriving;
}

/// Furnishes the next level, and only then lets the last one go.
fn arrive(
    ready: On<LevelReady>,
    ahead: Query<&Ahead>,
    last: Query<(Entity, &Here, &LevelMemory)>,
    mut journey: ResMut<Journey>,
    mut builder: LevelBuilder,
) {
    let level = ready.entity;
    let Ok(&Ahead { place, entrance }) = ahead.get(level) else {
        return;
    };
    let furnished = place.furnish(&mut builder, level);
    let entrance = furnished.and_then(|()| builder.find(level, entrance));
    let commands = &mut builder.commands;
    let entrance = match entrance {
        Ok(marker) => marker.transform.translation,
        Err(error) => {
            commands.entity(level).despawn();
            commands.trigger(Stranded::from(error));
            return;
        }
    };
    for (left, here, memory) in &last {
        journey.memories.insert(here.place, memory.clone());
        commands.entity(left).despawn();
    }
    let here = Here { place, entrance };
    commands.entity(level).remove::<Ahead>().insert(here);
    commands.insert_resource(place.sky());
    commands.trigger(Appear { at: entrance });
    journey.stage = Stage::Over;
}

/// The hero stays where they are. Without any place to be in, the game ends.
fn stay(
    stranded: On<Stranded>,
    here: Query<&Here>,
    mut journey: ResMut<Journey>,
    mut exit: MessageWriter<AppExit>,
) {
    error!("cannot go on: {}", describe(stranded.event()));
    journey.stage = Stage::Over;
    if here.is_empty() {
        exit.write(AppExit::error());
    }
}
