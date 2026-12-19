//! Fills levels with what several of them have.

use engine::asset::PropertyError;
use engine::prelude::*;

use crate::error::DemoError;
use crate::swarms::Embers;

pub fn find<'a>(level: &'a Level, name: &'static str) -> Result<&'a Marker, DemoError> {
    let marker = level.marker(name);
    marker.ok_or(DemoError::MissingMarker(name))
}

/// Adds a zone with the name, place and size of its marker.
pub fn add_zone(level: &mut Level, name: &'static str) -> Result<(), DemoError> {
    let marker = find(level, name)?;
    let zone = Zone::from_marker(marker).map_err(|source| wrong(marker, source))?;
    level.add_zone(name, zone);
    Ok(())
}

pub fn light_braziers(level: &mut Level) -> Result<(), DemoError> {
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

fn wrong(marker: &Marker, source: PropertyError) -> DemoError {
    DemoError::Marker {
        marker: marker.name.clone(),
        source,
    }
}
