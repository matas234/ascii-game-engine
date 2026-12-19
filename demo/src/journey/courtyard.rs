//! The moonlit courtyard, with its chapel, its pond and those who live there.

use bevy::prelude::*;
use glyphs::prelude::*;

use super::chapel::Chapel;
use super::{LevelBuilder, LevelError};
use crate::animals::{spawn_dragon, spawn_fox};
use crate::pond::Pond;
use crate::props::{BARREL_HEIGHT, CRATE_SIDE, spawn_props};
use crate::swarms::{Fireflies, Flowers, Grass};
use crate::weather::Bending;

const BLADES_PER_SQUARE_METRE: f32 = 160.0;
const FLOWERS_PER_SQUARE_METRE: f32 = 0.7;

/// The chapel's floor, where things can be stacked at once.
const CHAPEL_FLOOR: f32 = 0.3;

pub fn furnish(builder: &mut LevelBuilder, level: Entity) -> Result<(), LevelError> {
    builder.make_solid_except(level, &["water", "foliage", "drape"]);
    builder.commands.spawn((Pond::water(), ChildOf(level)));
    builder.add_door(level)?;
    let chapel = builder.add_zone(level, "Chapel")?;
    builder.commands.entity(chapel).insert(Chapel::default());
    grow_grass(builder, level);
    grow_flowers(builder, level);
    builder.light_braziers(level)?;
    release_fireflies(builder, level)?;
    spawn_props(builder, level, crate_spots(), barrel_spots());
    spawn_dragon(builder, level)?;
    spawn_fox(builder, level);
    Ok(())
}

pub fn moonlight() -> Sky {
    Sky {
        sun_direction: vec3(0.35, 0.75, -0.8).normalize(),
        sun_colour: vec3(0.42, 0.55, 0.85),
        ambient: vec3(0.1, 0.13, 0.22),
        ground_ambient: vec3(0.03, 0.03, 0.05),
    }
}

fn grow_grass(builder: &mut LevelBuilder, level: Entity) {
    let Bending { trampling, sway } = *builder.bending;
    let grass = Grass {
        trampling,
        sway,
        height: 0.24,
        fresh: vec3(0.16, 0.42, 0.17),
        faded: vec3(0.26, 0.34, 0.24),
        full_zoom: 120.0,
    };
    let faces = &builder.faces;
    let roots = faces.roots_on(level, "turf", BLADES_PER_SQUARE_METRE, 1);
    builder.add_swarm(level, roots, grass);
}

fn grow_flowers(builder: &mut LevelBuilder, level: Entity) {
    let Bending { trampling, sway } = *builder.bending;
    let flowers = Flowers {
        trampling,
        sway,
        colour: vec3(0.75, 0.8, 0.66),
        height: 0.32,
        wide: 0.15,
    };
    let faces = &builder.faces;
    let places = faces.roots_on(level, "turf", FLOWERS_PER_SQUARE_METRE, 2);
    builder.add_swarm(level, Flowers::roots(places), flowers);
}

fn release_fireflies(
    builder: &mut LevelBuilder,
    level: Entity,
) -> Result<(), LevelError> {
    let middle = builder.find(level, "Fireflies")?.transform.translation;
    let reach = vec3(8.0, 8.0, 1.0);
    let roots = Root::in_box(middle - reach, middle + reach, 90, 11);
    let fireflies = Fireflies {
        colour: vec3(0.75, 1.0, 0.25),
        roam: 0.8,
    };
    builder.add_swarm(level, roots, fireflies);
    Ok(())
}

/// A small pyramid in the chapel, and crates dropped on the grass and into the pond.
fn crate_spots() -> impl Iterator<Item = Vec3> {
    let pyramid = [(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)];
    let stacked = pyramid.map(|(along, level)| {
        let x = 15.5 + along * (CRATE_SIDE + 0.06);
        vec3(x, 7.0, CHAPEL_FLOOR + CRATE_SIDE * (level + 0.5))
    });
    let dropped = [vec3(-10.6, -12.4, 1.6), vec3(-9.4, -13.4, 1.6)];
    let adrift = [vec3(-5.2, 2.6, 0.8), vec3(-2.4, -0.6, 1.1)];
    stacked.into_iter().chain(dropped).chain(adrift)
}

fn barrel_spots() -> impl Iterator<Item = Vec3> {
    let chapel = CHAPEL_FLOOR + BARREL_HEIGHT / 2.0;
    [
        vec3(17.6, 7.2, chapel),
        vec3(18.3, 7.6, chapel),
        vec3(-10.2, -10.9, 1.6),
        vec3(-4.0, 3.4, 1.4),
    ]
    .into_iter()
}
