//! Crates and barrels to push around.

use bevy::gltf::Gltf;
use bevy::prelude::*;
use glyphs::prelude::*;
use glyphs_physics::bevy_rapier3d::prelude::Velocity;
use glyphs_physics::{Body, Shape};

use crate::hero::Hero;
use crate::journey::{Here, LevelBuilder};

pub const CRATE_SIDE: f32 = 0.8;
pub const BARREL_HEIGHT: f32 = 0.96;
const CRATE_KILOGRAMS: f32 = 60.0;
const BARREL_KILOGRAMS: f32 = 50.0;
/// Below everything. What gets here has fallen off the edge of the world.
const ABYSS: f32 = -10.0;

#[derive(Component)]
#[require(Remembered, Velocity)]
pub struct Prop;

pub fn plugin(app: &mut App) {
    app.add_systems(FixedUpdate, (forget_the_fallen, bring_hero_back));
}

pub fn spawn_props(
    builder: &mut LevelBuilder,
    level: Entity,
    crate_spots: impl IntoIterator<Item = Vec3>,
    barrel_spots: impl IntoIterator<Item = Vec3>,
) {
    let (crates, barrels) = (&builder.models.crates, &builder.models.barrels);
    let crates = crate_spots
        .into_iter()
        .enumerate()
        .map(|(number, at)| (format!("crate {number}"), crates, at, CRATE_KILOGRAMS));
    let barrels = barrel_spots.into_iter().enumerate().map(|(number, at)| {
        (format!("barrel {number}"), barrels, at, BARREL_KILOGRAMS)
    });
    for (name, model, at, kilograms) in crates.chain(barrels) {
        let prop = prop(name, model, at, kilograms);
        builder.commands.spawn((prop, ChildOf(level)));
    }
}

fn prop(name: String, model: &Handle<Gltf>, at: Vec3, kilograms: f32) -> impl Bundle {
    let shape = Shape::Hull;
    (
        Prop,
        Name::new(name),
        GlyphModel(model.clone()),
        Body::Moving { shape, kilograms },
        Transform::from_translation(at),
    )
}

fn forget_the_fallen(
    props: Query<(Entity, &Transform), With<Prop>>,
    mut commands: Commands,
) {
    let fallen = props.iter().filter(|(_, at)| at.translation.z <= ABYSS);
    fallen.for_each(|(prop, _)| commands.entity(prop).despawn());
}

fn bring_hero_back(
    hero: Single<(&mut Transform, &mut PreviousTransform), With<Hero>>,
    here: Single<&Here>,
) {
    let (mut place, mut previous) = hero.into_inner();
    if place.translation.z < ABYSS {
        place.translation = here.entrance;
        previous.0 = None;
    }
}
