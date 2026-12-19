//! Simulations that the courtyard's surfaces react to.

use glyphs::prelude::*;

/// Waves on water.
#[derive(Settings)]
pub struct Ripples {
    /// How fast waves travel. Stays calm up to 2.
    pub stiffness: f32,
    /// The share of motion left after each step.
    pub damping: f32,
    /// How strongly water is pulled back to its resting height.
    pub level: f32,
}

impl FieldRule for Ripples {
    const SHADER: GlyphShader = shader!("shaders/fields/ripples.wgsl");

    fn steps_per_update(&self) -> u32 {
        2
    }
}

/// Which way grass lies after something walked over it.
#[derive(Settings)]
pub struct Trampling {
    /// The share of it left after each step.
    pub memory: f32,
}

impl FieldRule for Trampling {
    const SHADER: GlyphShader = shader!("shaders/fields/trampling.wgsl");
}

/// How far grass leans in the wind. It swings like a spring.
#[derive(Settings)]
pub struct Sway {
    /// How far each metre a second of wind bends it.
    pub give: f32,
    /// How fast it swings back.
    pub stiffness: f32,
    /// How soon it stops swinging.
    pub damping: f32,
}

impl FieldRule for Sway {
    const SHADER: GlyphShader = shader!("shaders/fields/sway.wgsl");
}
