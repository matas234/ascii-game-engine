use glam::{Vec2, Vec3};
use rapier3d::control::{
    CharacterAutostep, CharacterCollision, CharacterLength,
    KinematicCharacterController,
};
use rapier3d::prelude::{Pose, QueryFilter, SharedShape, Vector};

use super::body::CHARACTER_GAP;
use super::convert::{from_rapier, to_rapier};
use super::{Capsule, GRAVITY, Physics};
use crate::scene::ObjectId;

const HIGHEST_STEP: f32 = 0.4;
const NARROWEST_STEP: f32 = 0.1;
const STEEPEST_CLIMB: f32 = 50.0_f32.to_radians();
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
    /// Zero on the ground, where the controller keeps the feet down by itself.
    /// Pressing down as well makes it lose whole steps now and then.
    fall_speed: f32,
}

impl Character {
    pub fn new(capsule: Capsule) -> Self {
        let fall_speed = 0.0;
        Self {
            capsule,
            fall_speed,
        }
    }
}

impl Physics {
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
        let wanted = velocity.extend(-character.fall_speed) * seconds;
        let middle = feet + Vec3::Z * character.capsule.middle();
        let pose = Pose::from_translation(to_rapier(middle));
        let shape = character.capsule.shape();
        let filter = QueryFilter::default().exclude_rigid_body(handle);
        let mut bumps = Vec::new();
        let moved = controller().move_shape(
            seconds,
            &self.rapier.query_pipeline_with_filter(filter),
            &*shape,
            &pose,
            to_rapier(wanted),
            |bump| bumps.push(bump),
        );
        let footing = match moved.grounded {
            true => Footing::Ground,
            false => Footing::Air,
        };
        character.fall_speed = match footing {
            Footing::Ground => 0.0,
            Footing::Air => character.fall_speed + GRAVITY * seconds,
        };
        self.shove(&shape, filter, &bumps, seconds);
        Some((from_rapier(moved.translation), footing))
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
        controller().solve_character_collision_impulses(
            seconds,
            &mut pipeline,
            &**shape,
            KILOGRAMS,
            bumps,
        );
    }
}

fn controller() -> KinematicCharacterController {
    KinematicCharacterController {
        up: Vector::Z,
        offset: CharacterLength::Absolute(CHARACTER_GAP),
        autostep: Some(CharacterAutostep {
            max_height: CharacterLength::Absolute(HIGHEST_STEP),
            min_width: CharacterLength::Absolute(NARROWEST_STEP),
            include_dynamic_bodies: false,
        }),
        max_slope_climb_angle: STEEPEST_CLIMB,
        min_slope_slide_angle: STEEPEST_CLIMB,
        snap_to_ground: Some(CharacterLength::Absolute(HIGHEST_STEP)),
        ..KinematicCharacterController::default()
    }
}
