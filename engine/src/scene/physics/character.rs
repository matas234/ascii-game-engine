use glam::{Vec2, Vec3};
use rapier3d::control::{
    CharacterAutostep, CharacterCollision, CharacterLength,
    KinematicCharacterController,
};
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::{PhysicsWorld, Pose, QueryFilter, Shape, SharedShape, Vector};

use super::body::CHARACTER_GAP;
use super::convert::{from_rapier, to_rapier};
use super::{Capsule, GRAVITY, Physics};
use crate::scene::ObjectId;

const HIGHEST_STEP: f32 = 0.4;
const NARROWEST_STEP: f32 = 0.1;
const STEEPEST_CLIMB: f32 = 50.0_f32.to_radians();
/// Feet this close to the ground stand on it.
const GROUND_REACH: f32 = 0.05;
/// How hard a character shoves, as the weight that leans into it.
const KILOGRAMS: f32 = 80.0;

/// What a character stands on after a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Footing {
    Ground,
    Air,
}

pub(super) struct Character {
    capsule: Capsule,
    motion: Motion,
}

#[derive(Clone, Copy)]
enum Motion {
    /// The controller keeps the feet down by itself. Pressing down as well makes it
    /// lose whole steps now and then.
    Standing,
    /// Gravity pulls, and the controller leaves the feet alone.
    Flying { rise_speed: f32 },
}

impl Character {
    pub fn new(capsule: Capsule) -> Self {
        Self {
            capsule,
            motion: Motion::Standing,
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

    fn footing(self) -> Footing {
        match self {
            Self::Standing => Footing::Ground,
            Self::Flying { .. } => Footing::Air,
        }
    }
}

impl Physics {
    /// Launches a character so that its feet get `height` metres up. Only works from
    /// the ground, and tells whether it did.
    pub fn jump(&mut self, id: ObjectId, height: f32) -> bool {
        let Some(character) = self.characters.get_mut(id) else {
            return false;
        };
        let Motion::Standing = character.motion else {
            return false;
        };
        let rise_speed = (2.0 * GRAVITY * height.max(0.0)).sqrt();
        character.motion = Motion::Flying { rise_speed };
        true
    }

    /// Moves a character's feet along the ground and lets it fall. The result is how
    /// far it got. `None` if the object is not a character.
    pub fn walk(
        &mut self,
        id: ObjectId,
        feet: Vec3,
        velocity: Vec2,
        seconds: f32,
    ) -> Option<(Vec3, Footing)> {
        let handle = self.bodies.get(id)?.handle;
        let character = self.characters.get_mut(id)?;
        let wanted = (velocity * seconds).extend(character.motion.rise(seconds));
        let middle = feet + Vec3::Z * character.capsule.middle();
        let pose = Pose::from_translation(to_rapier(middle));
        let shape = character.capsule.shape();
        let filter = QueryFilter::default().exclude_rigid_body(handle);
        let mut bumps = Vec::new();
        let moved = controller(character.motion).move_shape(
            seconds,
            &self.rapier.query_pipeline_with_filter(filter),
            &*shape,
            &pose,
            to_rapier(wanted),
            |bump| bumps.push(bump),
        );
        let risen = moved.translation.z;
        let motion = character.motion;
        let pose = Pose::from_translation(pose.translation + moved.translation);
        let on_ground =
            moved.grounded || has_ground_below(&self.rapier, &pose, &*shape, filter);
        let motion = motion.after(wanted.z, risen, on_ground, seconds);
        character.motion = motion;
        self.shove(&shape, filter, &bumps, seconds);
        Some((from_rapier(moved.translation), motion.footing()))
    }

    fn shove(
        &mut self,
        shape: &SharedShape,
        filter: QueryFilter,
        bumps: &[CharacterCollision],
        seconds: f32,
    ) {
        let rapier = &mut self.rapier;
        let mut pipeline = rapier.broad_phase.as_query_pipeline_mut(
            rapier.narrow_phase.query_dispatcher(),
            &mut rapier.bodies,
            &mut rapier.colliders,
            filter,
        );
        controller(Motion::Standing).solve_character_collision_impulses(
            seconds,
            &mut pipeline,
            &**shape,
            KILOGRAMS,
            bumps,
        );
    }
}

/// Rapier's controller misses the ground where a character stands on the open rim of a
/// mesh, such as a path that ends above the grass, though it does hold the character up.
fn has_ground_below(
    rapier: &PhysicsWorld,
    pose: &Pose,
    shape: &dyn Shape,
    filter: QueryFilter,
) -> bool {
    let options = ShapeCastOptions {
        target_distance: CHARACTER_GAP,
        max_time_of_impact: GROUND_REACH,
        ..ShapeCastOptions::default()
    };
    let queries = rapier.query_pipeline_with_filter(filter);
    let hit = queries.cast_shape(pose, Vector::NEG_Z, shape, options);
    hit.is_some_and(|(_, hit)| hit.normal1.z >= STEEPEST_CLIMB.cos())
}

fn controller(motion: Motion) -> KinematicCharacterController {
    let step = CharacterAutostep {
        max_height: CharacterLength::Absolute(HIGHEST_STEP),
        min_width: CharacterLength::Absolute(NARROWEST_STEP),
        include_dynamic_bodies: false,
    };
    let (autostep, snap_to_ground) = match motion {
        Motion::Standing => (Some(step), Some(step.max_height)),
        Motion::Flying { .. } => (None, None),
    };
    KinematicCharacterController {
        up: Vector::Z,
        offset: CharacterLength::Absolute(CHARACTER_GAP),
        autostep,
        max_slope_climb_angle: STEEPEST_CLIMB,
        min_slope_slide_angle: STEEPEST_CLIMB,
        snap_to_ground,
        ..KinematicCharacterController::default()
    }
}
