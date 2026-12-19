use glam::{Quat, Vec3};

use super::animation::Animation;
use super::model_store::ModelId;
use super::transform::Transform;
use crate::asset::ClipId;

slotmap::new_key_type! {
    /// Names an object in a world.
    pub struct ObjectId;
}

/// A model placed in the world.
#[derive(Clone, Debug)]
pub struct Object {
    pub transform: Transform,
    pub visible: bool,
    pub(crate) model: ModelId,
    pub(crate) role: Role,
    pub(crate) animation: Option<Animation>,
    previous: Transform,
}

/// Which character grid an object is drawn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// Shares the world's grid, so neighbouring pieces line up.
    Scenery,
    /// Carries its own grid along as it moves.
    Actor,
}

impl Object {
    /// Something that stays put, such as a floor or a tree.
    pub fn scenery(model: ModelId) -> Self {
        Self::new(model, Role::Scenery)
    }

    /// Something that moves.
    pub fn actor(model: ModelId) -> Self {
        Self::new(model, Role::Actor)
    }

    fn new(model: ModelId, role: Role) -> Self {
        Self {
            transform: Transform::default(),
            visible: true,
            model,
            role,
            animation: None,
            previous: Transform::default(),
        }
    }

    pub fn placed(self, transform: Transform) -> Self {
        Self {
            transform,
            previous: transform,
            ..self
        }
    }

    pub fn at(self, position: Vec3) -> Self {
        let transform = Transform {
            position,
            ..self.transform
        };
        self.placed(transform)
    }

    pub fn playing(mut self, clip: ClipId) -> Self {
        self.play(clip);
        self
    }

    /// Fades over to a clip. Does nothing if it is already playing.
    pub fn play(&mut self, clip: ClipId) {
        match &mut self.animation {
            Some(animation) => animation.fade_to(clip),
            None => self.animation = Some(Animation::new(clip)),
        }
    }

    pub fn set_animation_speed(&mut self, speed: f32) {
        if let Some(animation) = &mut self.animation {
            animation.speed = speed;
        }
    }

    /// Turns the model's front towards a direction along the ground.
    pub fn face(&mut self, direction: Vec3) {
        let along_ground = direction.truncate();
        if along_ground.length_squared() > 0.0 {
            // Models face -y, a quarter turn clockwise from +x.
            let turn = along_ground.to_angle() + std::f32::consts::FRAC_PI_2;
            self.transform.rotation = Quat::from_rotation_z(turn);
        }
    }

    /// Moves at once instead of gliding there between two updates.
    pub fn teleport(&mut self, transform: Transform) {
        self.transform = transform;
        self.previous = transform;
    }

    pub(crate) fn begin_tick(&mut self, seconds: f32) {
        self.previous = self.transform;
        if let Some(animation) = &mut self.animation {
            animation.advance(seconds);
        }
    }

    /// The transform `amount` of the way from the last update to this one.
    pub(crate) fn between(&self, amount: f32) -> Transform {
        self.previous.lerp(&self.transform, amount)
    }
}
