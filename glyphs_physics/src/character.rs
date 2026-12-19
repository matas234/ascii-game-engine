use bevy::prelude::*;
use bevy::transform::helper::TransformHelper;
use bevy_rapier3d::plugin::systems::update_character_controls;
use bevy_rapier3d::prelude::*;

use crate::{GRAVITY, PhysicsSystems};

/// The gap a character keeps to everything, which keeps its movement stable.
const GAP: f32 = 0.02;
const HIGHEST_STEP: f32 = 0.4;
const NARROWEST_STEP: f32 = 0.1;
const STEEPEST_CLIMB: f32 = 50.0_f32.to_radians();
/// Feet this close to the ground stand on it.
const GROUND_REACH: f32 = 0.05;
/// How hard a character shoves, as the weight that leans into it.
const KILOGRAMS: f32 = 80.0;
/// A character that is moved further than this in one update is put there at once, so
/// it does not knock over what is in between.
const FURTHEST_GLIDE: f32 = 1.0;

/// An upright pill that stands on the thing's origin. It moves by its `Walk`, and
/// pushes what is in its way. Its size does not follow the scale of the thing.
#[derive(Clone, Component, Copy, Debug, PartialEq)]
#[require(
    Transform,
    Walk,
    RigidBody = RigidBody::KinematicPositionBased,
    KinematicCharacterController = controller(),
    KinematicCharacterControllerOutput,
    ColliderScale = ColliderScale::Absolute(Vec3::ONE),
    ActiveEvents = ActiveEvents::COLLISION_EVENTS,
)]
pub struct Character {
    pub radius: f32,
    /// From the feet to the top of the head. At least twice the radius.
    pub height: f32,
}

/// How a character moves.
#[derive(Clone, Component, Copy, Debug, Default, PartialEq)]
pub struct Walk {
    /// Along the ground, in metres a second. It stays until the game changes it.
    pub velocity: Vec2,
    motion: Motion,
}

/// What a character stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Footing {
    Ground,
    Air,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Motion {
    /// The controller keeps the feet down by itself. Pressing down as well makes it
    /// lose whole steps now and then.
    #[default]
    Standing,
    /// Gravity pulls, and the controller leaves the feet alone.
    Flying { rise_speed: f32 },
}

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(
        FixedPreUpdate,
        (shape_characters, put_at_once)
            .in_set(PhysicsSystems::Step)
            .before(PhysicsSet::SyncBackend),
    )
    // Rapier would only walk them at the start of the next step, one update late.
    .add_systems(
        FixedPostUpdate,
        (
            hand_over_speeds,
            ask_to_move,
            update_character_controls,
            note_shoves,
            settle,
        )
            .chain()
            .in_set(PhysicsSystems::Walk),
    );
}

impl Walk {
    /// Launches the character so that its feet get `height` metres up. Only works from
    /// the ground, and tells whether it did.
    pub fn jump(&mut self, height: f32) -> bool {
        let Motion::Standing = self.motion else {
            return false;
        };
        let rise_speed = (2.0 * GRAVITY * height.max(0.0)).sqrt();
        self.motion = Motion::Flying { rise_speed };
        true
    }

    pub fn footing(&self) -> Footing {
        match self.motion {
            Motion::Standing => Footing::Ground,
            Motion::Flying { .. } => Footing::Air,
        }
    }
}

impl Motion {
    fn rise_speed(self) -> f32 {
        match self {
            Self::Standing => 0.0,
            Self::Flying { rise_speed } => rise_speed,
        }
    }

    /// How far it goes up in one step. Gravity slows it all the while, so the speed
    /// halfway through the step gives the exact distance.
    fn rise(self, seconds: f32) -> f32 {
        match self {
            Self::Standing => 0.0,
            Self::Flying { rise_speed } => {
                (rise_speed - GRAVITY * seconds / 2.0) * seconds
            }
        }
    }

    /// What follows a step that wanted to go up by `wanted` and went up by `risen`.
    /// The ground is still within reach when a jump starts, so it counts only for
    /// those who are not on their way up.
    fn after(self, wanted: f32, risen: f32, on_ground: bool, seconds: f32) -> Self {
        let is_rising = wanted > 0.0;
        if on_ground && !is_rising {
            return Self::Standing;
        }
        let hit_ceiling = is_rising && risen < wanted / 2.0;
        let speed = if hit_ceiling { 0.0 } else { self.rise_speed() };
        Self::Flying {
            rise_speed: speed - GRAVITY * seconds,
        }
    }

    fn autostep(self) -> Option<CharacterAutostep> {
        (self == Self::Standing).then_some(CharacterAutostep {
            max_height: CharacterLength::Absolute(HIGHEST_STEP),
            min_width: CharacterLength::Absolute(NARROWEST_STEP),
            include_dynamic_bodies: false,
        })
    }

    fn snap(self) -> Option<CharacterLength> {
        (self == Self::Standing).then_some(CharacterLength::Absolute(HIGHEST_STEP))
    }
}

impl Character {
    fn collider(self) -> Collider {
        let lowest = GAP + self.radius;
        let highest = (GAP + self.height - self.radius).max(lowest);
        Collider::capsule(Vec3::Z * lowest, Vec3::Z * highest, self.radius)
    }
}

fn controller() -> KinematicCharacterController {
    KinematicCharacterController {
        up: Vec3::Z,
        offset: CharacterLength::Absolute(GAP),
        max_slope_climb_angle: STEEPEST_CLIMB,
        min_slope_slide_angle: STEEPEST_CLIMB,
        custom_mass: Some(KILOGRAMS),
        ..default()
    }
}

fn shape_characters(
    mut commands: Commands,
    changed: Query<(Entity, &Character), Changed<Character>>,
) {
    for (entity, character) in &changed {
        commands.entity(entity).insert(character.collider());
    }
}

fn put_at_once(
    characters: Query<(Entity, &RapierRigidBodyHandle), With<Character>>,
    places: TransformHelper,
    mut rapier: Single<&mut RapierRigidBodySet, DefaultBodies>,
) {
    for (entity, handle) in &characters {
        let place = places.compute_global_transform(entity);
        let body = rapier.bodies.get_mut(handle.0);
        let (Ok(place), Some(body)) = (place, body) else {
            continue;
        };
        if place.translation().distance(body.translation()) >= FURTHEST_GLIDE {
            body.set_translation(place.translation(), true);
        }
    }
}

type DefaultBodies = With<DefaultRapierContext>;

/// Gives bodies the speeds that the game has set since the last step, so that shoves
/// add to them.
fn hand_over_speeds(
    things: Query<(&RapierRigidBodyHandle, &Velocity), Changed<Velocity>>,
    mut rapier: Single<&mut RapierRigidBodySet, DefaultBodies>,
) {
    for (handle, velocity) in &things {
        if let Some(body) = rapier.bodies.get_mut(handle.0) {
            body.set_linvel(velocity.linear, false);
            body.set_angvel(velocity.angular, false);
        }
    }
}

/// Rapier starts the next step with the speed in a thing's `Velocity`, if it has one,
/// so a shove that is missing there would be lost.
fn note_shoves(
    mut things: Query<(&RapierRigidBodyHandle, &mut Velocity)>,
    rapier: Single<&RapierRigidBodySet, DefaultBodies>,
) {
    for (handle, mut velocity) in &mut things {
        if let Some(body) = rapier.bodies.get(handle.0) {
            velocity.set_if_neq(Velocity {
                linear: body.linvel(),
                angular: body.angvel(),
            });
        }
    }
}

fn ask_to_move(
    time: Res<Time>,
    mut characters: Query<(&Walk, &mut KinematicCharacterController)>,
) {
    let seconds = time.delta_secs();
    for (walk, mut controller) in &mut characters {
        let along = walk.velocity * seconds;
        controller.translation = Some(along.extend(walk.motion.rise(seconds)));
        controller.autostep = walk.motion.autostep();
        controller.snap_to_ground = walk.motion.snap();
    }
}

type Moved = (
    Entity,
    &'static mut Walk,
    &'static KinematicCharacterController,
    &'static KinematicCharacterControllerOutput,
    &'static Collider,
);

/// Finds out what characters stand on after their step.
fn settle(
    time: Res<Time>,
    mut characters: Query<Moved>,
    places: TransformHelper,
    rapier: ReadRapierContext,
) -> Result {
    let rapier = rapier.single()?;
    for (entity, mut walk, controller, moved, collider) in &mut characters {
        // Rapier does not know the character yet.
        if controller.translation.is_some() {
            continue;
        }
        let feet = places.compute_global_transform(entity)?.translation();
        let on_ground =
            moved.grounded || has_ground_below(&rapier, entity, feet, collider);
        let wanted = moved.desired_translation.z;
        let risen = moved.effective_translation.z;
        let motion = walk.motion;
        walk.motion = motion.after(wanted, risen, on_ground, time.delta_secs());
    }
    Ok(())
}

/// Rapier's controller misses the ground where a character stands on the open rim of a
/// mesh, such as a path that ends above the grass, though it does hold the character
/// up.
fn has_ground_below(
    rapier: &RapierContext,
    character: Entity,
    feet: Vec3,
    collider: &Collider,
) -> bool {
    let options = ShapeCastOptions {
        target_distance: GAP,
        max_time_of_impact: GROUND_REACH,
        ..default()
    };
    let others = QueryFilter::new().exclude_rigid_body(character);
    let hit = rapier.with_query_pipeline(others, |pipeline| {
        pipeline.cast_shape(feet, Quat::IDENTITY, Vec3::NEG_Z, collider, options)
    });
    let touched = hit.and_then(|(_, hit)| hit.details);
    touched.is_some_and(|touched| touched.normal1.z >= STEEPEST_CLIMB.cos())
}
