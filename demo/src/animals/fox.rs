use bevy::prelude::*;
use glyphs::prelude::*;
use glyphs_physics::Character;

use crate::journey::LevelBuilder;
use crate::moves::Repertoire;

/// The file is in centimetres.
const SCALE: f32 = 0.011;

/// Stands near the start and looks around. Its colours come from a texture.
pub fn spawn_fox(builder: &mut LevelBuilder, level: Entity) {
    let place = Transform {
        translation: vec3(-13.4, -10.0, 1.5),
        rotation: Quat::from_rotation_z(1.0),
        scale: Vec3::splat(SCALE),
    };
    builder.commands.spawn((
        GlyphModel(builder.models.fox.clone()),
        Repertoire(&["Survey"]),
        Character {
            radius: 0.25,
            height: 0.8,
        },
        place,
        ChildOf(level),
    ));
}
