//! Ripples and splashes where things move through the water.

use bevy::prelude::*;
use glyphs::prelude::*;
use glyphs::scene::{BurstId, FieldId};
use glyphs_physics::bevy_rapier3d::prelude::Velocity;
use glyphs_physics::{Buoyant, PhysicsSystems, Walk, Water};

use crate::bursts::{Effects, Splash};
use crate::fields::Ripples;
use crate::hero::{Hero, Landed};
use crate::journey::{Here, Place, is_in};
use crate::props::Prop;

const MIDDLE: Vec2 = vec2(-4.0, 1.0);
const SIZE: Vec2 = Vec2::splat(13.0);
const LEVEL: f32 = -0.1;
const SWELL: f32 = 0.03;

#[derive(Resource)]
pub struct Pond {
    ripples: FieldId,
    splash: BurstId,
}

/// Knows when something that moves through water should make its next ripple.
#[derive(Component)]
struct Wake {
    stride: f32,
    since_ripple: f32,
}

/// Marks a prop that lies in the water.
#[derive(Component)]
struct Wet;

pub fn plugin(app: &mut App) {
    app.register_required_components_with::<Hero, Wake>(|| Wake::every(0.35))
        .register_required_components_with::<Prop, Wake>(|| Wake::every(0.1))
        .add_observer(land)
        .add_systems(FixedUpdate, rock)
        .add_systems(
            FixedPostUpdate,
            wade.after(PhysicsSystems::Walk)
                .run_if(is_in(Place::Courtyard)),
        );
}

impl Pond {
    pub fn new(ripples: FieldId, bursts: &mut Bursts) -> Self {
        let splash = Splash {
            colour: vec3(0.55, 0.8, 1.0),
            level: LEVEL,
        };
        Self {
            ripples,
            splash: bursts.add(splash),
        }
    }

    pub fn area() -> Area {
        Area::around(MIDDLE, SIZE)
    }

    pub fn waves() -> Ripples {
        Ripples {
            stiffness: 0.4,
            damping: 0.994,
            level: 0.004,
        }
    }

    pub fn water() -> (Water, Transform) {
        let water = Water {
            size: SIZE,
            swell: SWELL,
        };
        (water, Transform::from_translation(MIDDLE.extend(LEVEL)))
    }

    /// Pushes the surface down by up to `depth` metres.
    fn press(&self, fields: &mut Fields, position: Vec3, radius: f32, depth: f32) {
        let stamp = Stamp {
            position: position.truncate(),
            radius,
            value: vec4(-depth, 0.0, 0.0, 0.0),
        };
        fields.stamp(self.ripples, stamp);
    }

    /// Throws up drops where something hits the water, in metres a second.
    fn splash(&self, bursts: &mut Bursts, position: Vec3, speed: f32) {
        let drops = Burst {
            position: position.truncate().extend(LEVEL + 0.1),
            velocity: Vec3::Z * (1.0 + 0.5 * speed).min(3.5),
            spread: (0.6 + 0.35 * speed).min(2.5),
            count: (14.0 * speed).min(80.0) as u32,
        };
        bursts.set_off(self.splash, drops);
    }
}

impl Wake {
    /// A wake with a ripple after each `stride` metres.
    fn every(stride: f32) -> Self {
        Self {
            stride,
            since_ripple: 0.0,
        }
    }

    /// Counts the metres of one update and tells whether a ripple is due.
    fn moves(&mut self, metres: f32) -> bool {
        self.since_ripple += metres;
        let is_due = self.since_ripple >= self.stride;
        if is_due {
            self.since_ripple = 0.0;
        }
        is_due
    }
}

fn wade(
    hero: Single<(&Transform, &Walk, &mut Wake), With<Hero>>,
    pond: Res<Pond>,
    time: Res<Time>,
    mut fields: ResMut<Fields>,
    mut bursts: ResMut<Bursts>,
) {
    let (place, walk, mut wake) = hero.into_inner();
    let feet = place.translation;
    let speed = walk.velocity.length();
    if wake.moves(speed * time.delta_secs()) && feet.z < LEVEL {
        pond.press(&mut fields, feet, 0.4, 0.35);
        pond.splash(&mut bursts, feet, speed * 0.2);
    }
}

fn land(
    landed: On<Landed>,
    here: Single<&Here>,
    pond: Res<Pond>,
    effects: Res<Effects>,
    mut fields: ResMut<Fields>,
    mut bursts: ResMut<Bursts>,
) {
    const LANDING_SPEED: f32 = 4.5;
    let feet = landed.feet;
    if here.place == Place::Courtyard && feet.z < LEVEL {
        pond.press(&mut fields, feet, 0.6, 0.5);
        pond.splash(&mut bursts, feet, LANDING_SPEED);
    } else {
        effects.puff_dust(&mut bursts, feet);
    }
}

type Floating = (
    Entity,
    &'static Transform,
    &'static Velocity,
    &'static Buoyant,
    &'static mut Wake,
    Has<Wet>,
);

/// Ripples the pond around what floats, and splashes when it falls in. Faster things
/// press the water deeper.
fn rock(
    mut props: Query<Floating, With<Prop>>,
    pond: Res<Pond>,
    time: Res<Time>,
    mut fields: ResMut<Fields>,
    mut bursts: ResMut<Bursts>,
    mut commands: Commands,
) {
    for (prop, place, velocity, buoyant, mut wake, was_wet) in &mut props {
        if !is_afloat(buoyant) {
            commands.entity(prop).remove::<Wet>();
            continue;
        }
        let speed = velocity.linear.length();
        if !was_wet {
            commands.entity(prop).insert(Wet);
            pond.splash(&mut bursts, place.translation, speed);
        }
        if wake.moves(speed * time.delta_secs()) {
            let depth = (0.06 + 0.12 * speed).min(0.5);
            pond.press(&mut fields, place.translation, 0.6, depth);
        }
    }
}

pub fn is_afloat(buoyant: &Buoyant) -> bool {
    let submerged = buoyant.submerged();
    submerged > 0.0 && submerged < 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wake_ripples_once_for_each_stride() {
        let mut wake = Wake::every(1.0);
        let ripples = (0..12).filter(|_| wake.moves(0.25)).count();
        assert_eq!(ripples, 3);
    }
}
