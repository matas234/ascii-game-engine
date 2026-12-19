use bevy::prelude::{Component, Resource, Transform};
use glam::Vec3;

/// A light that shines in every direction from its entity, such as a torch. As a child
/// of a joint, it moves with the joint.
#[derive(Clone, Copy, Component, Debug, PartialEq)]
#[require(Transform)]
pub struct GlyphLight {
    /// Linear RGB.
    pub colour: Vec3,
    /// Brightness one metre away.
    pub strength: f32,
    /// How far it reaches, in metres.
    pub radius: f32,
    pub casts_shadows: bool,
}

impl Default for GlyphLight {
    fn default() -> Self {
        Self {
            colour: Vec3::ONE,
            strength: 1.0,
            radius: 8.0,
            casts_shadows: false,
        }
    }
}

/// Light from far away that reaches everything, and the faint light of the sky.
#[derive(Clone, Copy, Debug, PartialEq, Resource)]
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
