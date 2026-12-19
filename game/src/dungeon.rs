//! The dungeon under the courtyard.

use engine::prelude::*;
use engine::scene::Sky;

use crate::demo::asset;
use crate::error::DemoError;
use crate::level_parts::{add_zone, light_braziers};
use crate::place::DOOR;
use crate::props::Props;

pub fn fill() -> Result<Level, DemoError> {
    let mut level = Level::load(asset("levels/dungeon.blend"))?;
    level.make_solid_except(&[])?;
    add_zone(&mut level, DOOR)?;
    light_braziers(&mut level)?;
    let spots = |name| {
        let markers = level.markers_named(name).into_iter();
        markers.map(|marker| marker.transform.position).collect()
    };
    let (crates, barrels): (Vec<Vec3>, Vec<Vec3>) = (spots("Crate"), spots("Barrel"));
    Props::fill(&mut level, crates, barrels)?;
    Ok(level)
}

/// Just enough to make out the walls where no fire burns.
pub fn gloom() -> Sky {
    Sky {
        sun_colour: Vec3::ZERO,
        ambient: vec3(0.05, 0.055, 0.075),
        ground_ambient: vec3(0.02, 0.02, 0.025),
        ..Sky::default()
    }
}
