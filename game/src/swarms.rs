//! Glyphs that leave the character grid.

use engine::prelude::*;

#[derive(Settings)]
pub struct Grass {
    pub trampling: FieldId,
    /// Metres from the ground to the glyph of the tallest blade.
    pub height: f32,
    /// How far the wind bends it.
    pub give: f32,
    /// Colour of the freshest blades.
    pub tip: Vec3,
}

impl SwarmRule for Grass {
    const SHADER: Shader = shader!("shaders/swarms/grass.wgsl");
}

#[derive(Settings)]
pub struct Fireflies {
    pub colour: Vec3,
    /// How far each one strays, in metres.
    pub roam: f32,
}

impl SwarmRule for Fireflies {
    const SHADER: Shader = shader!("shaders/swarms/fireflies.wgsl");
}

#[derive(Settings)]
pub struct Embers {
    /// How high they rise, in metres.
    pub height: f32,
}

impl SwarmRule for Embers {
    const SHADER: Shader = shader!("shaders/swarms/embers.wgsl");

    fn size(&self) -> CellSize {
        CellSize::Small
    }
}
