//! Fills the courtyard's level. Everything in it comes and goes with the level.

use engine::prelude::*;

use crate::demo::asset;
use crate::error::DemoError;
use crate::level_parts::{add_zone, find, light_braziers};
use crate::place::DOOR;
use crate::pond::Pond;
use crate::props::{BARREL_HEIGHT, CRATE_SIDE, Props};
use crate::swarms::{Fireflies, Flowers, Grass};

const BLADES_PER_SQUARE_METRE: f32 = 160.0;
const FLOWERS_PER_SQUARE_METRE: f32 = 0.7;

/// The chapel's floor, where things can be stacked at once.
const CHAPEL_FLOOR: f32 = 0.3;

/// The fields that plants bend to.
#[derive(Clone, Copy)]
pub struct Bending {
    pub trampling: FieldId,
    pub sway: FieldId,
}

pub fn fill(bending: Bending) -> Result<Level, DemoError> {
    let mut level = Level::load(asset("levels/courtyard.blend"))?;
    level.make_solid_except(&["water", "foliage", "drape"])?;
    level.add_water("pond", Pond::water());
    for name in ["Chapel", "Dragon's lair", DOOR] {
        add_zone(&mut level, name)?;
    }
    grow_grass(&mut level, bending);
    grow_flowers(&mut level, bending);
    light_braziers(&mut level)?;
    release_fireflies(&mut level)?;
    Props::fill(&mut level, crate_spots(), barrel_spots())?;
    Ok(level)
}

fn grow_grass(level: &mut Level, Bending { trampling, sway }: Bending) {
    let grass = Grass {
        trampling,
        sway,
        height: 0.24,
        fresh: vec3(0.16, 0.42, 0.17),
        faded: vec3(0.26, 0.34, 0.24),
        sparse_zoom: 64.0,
        full_zoom: 120.0,
    };
    level.add_swarm(level.roots_on("turf", BLADES_PER_SQUARE_METRE, 1), grass);
}

fn grow_flowers(level: &mut Level, Bending { trampling, sway }: Bending) {
    let flowers = Flowers {
        trampling,
        sway,
        colour: vec3(0.75, 0.8, 0.66),
        height: 0.32,
        wide: 0.15,
        sparse_zoom: 64.0,
    };
    let places = level.roots_on("turf", FLOWERS_PER_SQUARE_METRE, 2);
    level.add_swarm(Flowers::roots(places), flowers);
}

fn release_fireflies(level: &mut Level) -> Result<(), DemoError> {
    let middle = find(level, "Fireflies")?.transform.position;
    let reach = vec3(8.0, 8.0, 1.0);
    let roots = Root::in_box(middle - reach, middle + reach, 90, 11);
    let fireflies = Fireflies {
        colour: vec3(0.75, 1.0, 0.25),
        roam: 0.8,
    };
    level.add_swarm(roots, fireflies);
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
