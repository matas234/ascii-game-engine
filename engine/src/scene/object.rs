use glam::{Quat, Vec3};

use super::animation::{Animation, Ending};
use super::model_store::ModelId;
use super::transform::Transform;
use crate::asset::ClipId;

slotmap::new_key_type! {
    /// Names an object in a world.
    pub struct ObjectId;
}

/// A model placed in a world. Objects of a `Level` have the `Model` itself, because a
/// level knows no ids of a world.
#[derive(Clone, Debug)]
pub struct Object<M = ModelId> {
    pub transform: Transform,
    pub visible: bool,
    pub(crate) model: M,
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

impl<M> Object<M> {
    /// Something that stays put, such as a floor or a tree.
    pub fn scenery(model: M) -> Self {
        Self::new(model, Role::Scenery)
    }

    /// Something that moves.
    pub fn actor(model: M) -> Self {
        Self::new(model, Role::Actor)
    }

    fn new(model: M, role: Role) -> Self {
        Self {
            transform: Transform::default(),
            visible: true,
            model,
            role,
            animation: None,
            previous: Transform::default(),
        }
    }

    /// The same object in a place that knows the model by another name.
    pub(crate) fn with_model<N>(&self, model: N) -> Object<N> {
        Object {
            transform: self.transform,
            visible: self.visible,
            model,
            role: self.role,
            animation: self.animation.clone(),
            previous: self.previous,
        }
    }

    pub(crate) fn become_actor(&mut self) {
        self.role = Role::Actor;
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

    /// Does not show the object in the world. Use it for what only a portrait shows.
    pub fn hidden(self) -> Self {
        Self {
            visible: false,
            ..self
        }
    }

    pub fn playing(mut self, clip: ClipId) -> Self {
        self.play(clip);
        self
    }

    /// Fades over to a clip and loops it. Goes on if it is already playing.
    pub fn play(&mut self, clip: ClipId) {
        self.animate(clip, Ending::Loop);
    }

    /// Fades over to a clip and keeps its last pose, such as for a sword swing. Goes on
    /// if it is already playing, so play another clip before playing it again.
    pub fn play_once(&mut self, clip: ClipId) {
        self.animate(clip, Ending::Hold);
    }

    fn animate(&mut self, clip: ClipId, ending: Ending) {
        match &mut self.animation {
            Some(animation) => animation.fade_to(clip, ending),
            None => self.animation = Some(Animation::new(clip, ending)),
        }
    }

    /// How many seconds of a clip have played since it began, loops included. `None`
    /// while another one plays.
    pub fn seconds_into(&self, clip: ClipId) -> Option<f32> {
        self.animation.as_ref()?.seconds_into(clip)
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
