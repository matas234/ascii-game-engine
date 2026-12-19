//! The dungeon under the courtyard.

use bevy::prelude::*;
use glyphs::prelude::*;

use super::{LevelBuilder, LevelError};
use crate::props::spawn_props;

pub fn furnish(builder: &mut LevelBuilder, level: Entity) -> Result<(), LevelError> {
    builder.make_solid_except(level, &[]);
    builder.add_door(level)?;
    builder.light_braziers(level)?;
    let spots = |name| {
        let markers = builder.markers.starting_with(level, name).into_iter();
        markers.map(|marker| marker.transform.translation)
    };
    let (crates, barrels) = (spots("Crate"), spots("Barrel"));
    spawn_props(builder, level, crates, barrels);
    Ok(())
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
