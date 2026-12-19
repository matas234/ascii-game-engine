//! The knight the player steers.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;
use glyphs::Joints;
use glyphs::prelude::*;
use glyphs_physics::bevy_rapier3d::prelude::ExternalImpulse;
use glyphs_physics::{Body, Character, Footing, PhysicsSystems, Region, Walk};

use crate::bursts::Effects;
use crate::models::Models;
use crate::moves::{Moves, Repertoire};
use crate::steering::Steering;
use crate::strike::{FindHits, Hit, Strike};

const IDLE: &str = "Idle";
const WALK: &str = "Walk";
const RUN: &str = "Run";
const JUMP: &str = "Jump";
const SWING: &str = "Swing";

const WALK_SPEED: f32 = 1.9;
const RUN_SPEED: f32 = 4.2;
// How fast the feet move in the clips as made in Blender, in metres a second.
const WALK_CLIP_SPEED: f32 = 0.94;
const RUN_CLIP_SPEED: f32 = 2.84;
const JUMP_HEIGHT: f32 = 1.0;
/// How much of its speed the hero keeps during a swing.
const SWING_SPEED: f32 = 0.2;
/// What a swing gives to what it hits, in kilogram metres a second.
const SWING_IMPULSE: f32 = 220.0;
/// Falls shorter than this, such as off a kerb, are no landing.
const LANDING_SECONDS: f32 = 0.25;
const HEALED_PER_SECOND: f32 = 0.02;
/// What is left of the hero's health after a blow, at least.
const LAST_BREATH: f32 = 0.05;
const BLOW: f32 = 0.3;
const THROWN_SPEED: f32 = 6.0;
const THROWN_HEIGHT: f32 = 0.5;
const STATURE: Character = Character {
    radius: 0.3,
    height: 1.8,
};
const TORCH_COLOUR: Vec3 = vec3(1.0, 0.52, 0.18);

#[derive(Component)]
#[require(Health, AirTime)]
pub struct Hero;

/// From 0 to 1.
#[derive(Component)]
pub struct Health(pub f32);

/// How long the hero has been in the air, in seconds.
#[derive(Component, Default)]
struct AirTime(f32);

/// Flies where a blow sent it, until it lands.
#[derive(Component)]
struct Thrown;

#[derive(Component)]
#[require(GlyphLight = torch_light())]
pub struct Torch {
    pub is_lit: bool,
}

/// Puts the hero somewhere at once, and the camera with them.
#[derive(Clone, Copy, Debug, Event)]
pub struct Appear {
    pub at: Vec3,
}

/// The hero is hurt, and flies away from who struck.
#[derive(Clone, Copy, Debug, EntityEvent)]
pub struct Struck {
    pub entity: Entity,
    pub from: Vec3,
}

/// A jump or a fall ended.
#[derive(Clone, Copy, Debug, Event)]
pub struct Landed {
    pub feet: Vec3,
}

impl Default for Health {
    fn default() -> Self {
        Self(1.0)
    }
}

pub fn plugin(app: &mut App) {
    app.add_observer(appear)
        .add_observer(hold_torch)
        .add_observer(knock_away)
        .add_observer(fly_away)
        .add_systems(
            FixedUpdate,
            (steer.before(FindHits), heal, flicker.after(steer)),
        )
        .add_systems(
            FixedPostUpdate,
            (feel_the_ground, animate)
                .chain()
                .after(PhysicsSystems::Walk),
        );
}

fn appear(
    appeared: On<Appear>,
    hero: Option<Single<(&mut Transform, &mut PreviousTransform), With<Hero>>>,
    models: Res<Models>,
    mut commands: Commands,
) {
    let Some(hero) = hero else {
        commands.spawn((
            Hero,
            STATURE,
            GlyphModel(models.knight.clone()),
            Repertoire(&[IDLE, WALK, RUN, JUMP, SWING]),
            sword(),
            Transform::from_translation(appeared.at),
        ));
        return;
    };
    let (mut place, mut previous) = hero.into_inner();
    place.translation = appeared.at;
    previous.0 = None;
}

fn sword() -> Strike {
    Strike {
        clip: SWING,
        danger: 0.3..0.62,
        joint: "sword",
        region: Region::Box {
            size: vec3(0.2, 0.95, 0.2),
        },
        reach: 0.56,
    }
}

fn torch_light() -> GlyphLight {
    GlyphLight {
        colour: TORCH_COLOUR,
        radius: 11.0,
        casts_shadows: true,
        ..default()
    }
}

/// Its joints are there once its model has spawned.
fn hold_torch(
    spawned: On<WorldInstanceReady>,
    heroes: Query<(), With<Hero>>,
    joints: Joints,
    mut commands: Commands,
) {
    if !heroes.contains(spawned.entity) {
        return;
    }
    match joints.find(spawned.entity, "torch_tip") {
        Ok(tip) => {
            commands.spawn((Torch { is_lit: true }, ChildOf(tip)));
        }
        Err(error) => error!("the hero holds no torch: {error}"),
    }
}

fn flicker(mut torches: Query<(&Torch, &mut GlyphLight)>, time: Res<Time>) {
    let now = time.elapsed_secs();
    let flicker = (now * 11.0).sin() * 0.35 + (now * 17.3).sin() * 0.25;
    for (torch, mut light) in &mut torches {
        light.strength = if torch.is_lit {
            12.0 + 2.0 * flicker
        } else {
            0.0
        };
    }
}

fn heal(mut health: Single<&mut Health, With<Hero>>, time: Res<Time>) {
    health.0 = (health.0 + HEALED_PER_SECOND * time.delta_secs()).min(1.0);
}

type Steered = (With<Hero>, Without<Thrown>);

fn steer(
    hero: Single<(Entity, &mut Walk, &mut Transform), Steered>,
    steering: Res<Steering>,
    mut moves: Moves,
) {
    let (hero, mut walk, mut place) = hero.into_inner();
    let wish = steering.wish();
    let is_swinging = moves.progress(hero, SWING).is_some();
    let speed = match wish.runs {
        _ if is_swinging => WALK_SPEED * SWING_SPEED,
        true => RUN_SPEED,
        false => WALK_SPEED,
    };
    walk.velocity = walk.velocity.lerp(wish.direction * speed, 0.2);
    if is_swinging {
        return;
    }
    if wish.direction != Vec2::ZERO {
        // Models face -y, a quarter turn clockwise from +x.
        let turn = walk.velocity.to_angle() + FRAC_PI_2;
        place.rotation = Quat::from_rotation_z(turn);
    }
    if wish.swings {
        moves.play_once(hero, SWING);
    } else if wish.jumps {
        walk.jump(JUMP_HEIGHT);
    }
}

/// Sends what the blade hit flying.
fn knock_away(
    hit: On<Hit>,
    heroes: Query<&Transform, With<Hero>>,
    bodies: Query<&Body>,
    effects: Res<Effects>,
    mut bursts: ResMut<Bursts>,
    mut commands: Commands,
) {
    let Ok(place) = heroes.get(hit.striker) else {
        return;
    };
    let forward = place.rotation * Vec3::NEG_Y;
    let impulse = (forward + Vec3::Z * 0.4) * SWING_IMPULSE;
    let is_loose = |&&thing: &&Entity| {
        let body = bodies.get(thing);
        matches!(body, Ok(Body::Moving { .. }))
    };
    for &thing in hit.things.iter().filter(is_loose) {
        commands.entity(thing).insert(ExternalImpulse {
            impulse,
            torque_impulse: Vec3::ZERO,
        });
    }
    effects.strike_sparks(&mut bursts, hit.at);
}

fn fly_away(
    struck: On<Struck>,
    mut heroes: Query<(&Transform, &mut Walk, &mut Health), With<Hero>>,
    mut commands: Commands,
) {
    let Ok((place, mut walk, mut health)) = heroes.get_mut(struck.entity) else {
        return;
    };
    let away = (place.translation - struck.from).truncate();
    walk.velocity = away.normalize_or(Vec2::NEG_Y) * THROWN_SPEED;
    walk.jump(THROWN_HEIGHT);
    health.0 = (health.0 - BLOW).max(LAST_BREATH);
    commands.entity(struck.entity).insert(Thrown);
}

fn feel_the_ground(
    hero: Single<(Entity, &Walk, &Transform, &mut AirTime), With<Hero>>,
    time: Res<Time>,
    mut commands: Commands,
) {
    let (hero, walk, place, mut air_time) = hero.into_inner();
    if walk.footing() == Footing::Air {
        air_time.0 += time.delta_secs();
        return;
    }
    commands.entity(hero).remove::<Thrown>();
    if std::mem::take(&mut air_time.0) > LANDING_SECONDS {
        let feet = place.translation;
        commands.trigger(Landed { feet });
    }
}

fn animate(hero: Single<(Entity, &Walk), With<Hero>>, mut moves: Moves) {
    let (hero, walk) = *hero;
    if moves.progress(hero, SWING).is_some() {
        return;
    }
    let speed = walk.velocity.length();
    let (clip, rate) = match (walk.footing(), speed) {
        (Footing::Air, _) => (JUMP, 1.0),
        (_, 0.0..0.2) => (IDLE, 1.0),
        (_, 0.2..2.6) => (WALK, speed / WALK_CLIP_SPEED),
        _ => (RUN, speed / RUN_CLIP_SPEED),
    };
    moves.play(hero, clip, rate);
}
