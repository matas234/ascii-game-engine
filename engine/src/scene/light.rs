use glam::Vec3;

use super::{JointId, ObjectId};

slotmap::new_key_type! {
    /// Names a light in a world.
    pub struct LightId;
}

/// A light that shines in every direction, such as a torch.
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    pub place: LightPlace,
    /// Linear RGB.
    pub colour: Vec3,
    /// Brightness one metre away.
    pub strength: f32,
    /// How far it reaches, in metres.
    pub radius: f32,
    pub casts_shadows: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LightPlace {
    At(Vec3),
    /// Moves with a joint of an animated object.
    Joint(JointId),
}

impl Light {
    pub fn at(position: Vec3) -> Self {
        Self::placed(LightPlace::At(position))
    }

    pub fn on_joint(joint: JointId) -> Self {
        Self::placed(LightPlace::Joint(joint))
    }

    fn placed(place: LightPlace) -> Self {
        Self {
            place,
            colour: Vec3::ONE,
            strength: 1.0,
            radius: 8.0,
            casts_shadows: false,
        }
    }

    /// One on a joint stays there.
    pub(crate) fn moved(self, by: Vec3) -> Self {
        let place = match self.place {
            LightPlace::At(position) => LightPlace::At(position + by),
            LightPlace::Joint(joint) => LightPlace::Joint(joint),
        };
        Self { place, ..self }
    }

    pub(crate) fn is_on(&self, object: ObjectId) -> bool {
        matches!(&self.place, LightPlace::Joint(joint) if joint.object == object)
    }

    pub fn coloured(self, colour: Vec3) -> Self {
        Self { colour, ..self }
    }

    pub fn reaching(self, radius: f32) -> Self {
        Self { radius, ..self }
    }

    pub fn with_strength(self, strength: f32) -> Self {
        Self { strength, ..self }
    }

    pub fn with_shadows(self) -> Self {
        Self {
            casts_shadows: true,
            ..self
        }
    }
}

/// Light from far away that reaches everything, and the faint light of the sky.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    /// Where the sun or moon shines, so its z is below zero.
    pub sun_direction: Vec3,
    pub sun_colour: Vec3,
    /// Light on surfaces that face up, shadowed or not.
    pub ambient: Vec3,
    /// Light on surfaces that face down.
    pub ground_ambient: Vec3,
}

impl Default for Sky {
    fn default() -> Self {
        Self {
            sun_direction: Vec3::new(0.6, 0.25, -0.75),
            sun_colour: Vec3::splat(0.9),
            ambient: Vec3::splat(0.12),
            ground_ambient: Vec3::splat(0.05),
        }
    }
}
