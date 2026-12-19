//! Fills the courtyard's level. Everything in it comes and goes with the level.

use engine::asset::PropertyError;
use engine::prelude::*;

use crate::courtyard::{CourtyardError, asset, find};
use crate::pond::Pond;
use crate::props::Props;
use crate::swarms::{Embers, Fireflies, Flowers, Grass};

const BLADES_PER_SQUARE_METRE: f32 = 160.0;
const FLOWERS_PER_SQUARE_METRE: f32 = 0.7;

/// The fields that plants bend to.
#[derive(Clone, Copy)]
pub struct Bending {
    pub trampling: FieldId,
    pub sway: FieldId,
}

pub fn fill(bending: Bending) -> Result<Level, CourtyardError> {
    let mut level = Level::load(asset("levels/courtyard.blend"))?;
    level.make_solid_except(&["water", "foliage", "drape"])?;
    level.add_water("pond", Pond::water());
    for name in ["Chapel", "Dragon's lair"] {
        add_zone(&mut level, name)?;
    }
    grow_grass(&mut level, bending);
    grow_flowers(&mut level, bending);
    light_braziers(&mut level)?;
    release_fireflies(&mut level)?;
    Props::fill(&mut level)?;
    Ok(level)
}

/// Adds a zone with the name, place and size of its marker.
fn add_zone(level: &mut Level, name: &'static str) -> Result<(), CourtyardError> {
    let marker = find(level, name)?;
    let zone = Zone::from_marker(marker).map_err(|source| wrong(marker, source))?;
    level.add_zone(name, zone);
    Ok(())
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

fn light_braziers(level: &mut Level) -> Result<(), CourtyardError> {
    for marker in level.markers_named("Brazier light") {
        let light = brazier_light(&marker).map_err(|source| wrong(&marker, source))?;
        let fire = marker.transform.position - Vec3::Z * 0.5;
        let spread = vec3(0.3, 0.3, 0.1);
        let roots = Root::in_box(fire - spread, fire + spread, 60, 5);
        level.add_light(marker.name, light);
        level.add_swarm(roots, Embers { height: 1.6 });
    }
    Ok(())
}

fn brazier_light(marker: &Marker) -> Result<Light, PropertyError> {
    let properties = &marker.properties;
    Ok(Light::at(marker.transform.position)
        .coloured(properties.colour("colour")?)
        .reaching(properties.number("radius")?)
        .with_strength(properties.number("strength")? * 10.0)
        .with_shadows())
}

fn release_fireflies(level: &mut Level) -> Result<(), CourtyardError> {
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

fn wrong(marker: &Marker, source: PropertyError) -> CourtyardError {
    CourtyardError::Marker {
        marker: marker.name.clone(),
        source,
    }
}
