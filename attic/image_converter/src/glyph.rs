use glam::{Vec3, Vec4};

/// One character on screen. Colours are linear RGBA; rotation is in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub character: char,
    pub position: Vec3,
    pub scale: f32,
    pub rotation: f32,
    pub colour: Vec4,
    pub glow: f32,
    pub glow_colour: Vec3,
    pub background: Vec4,
}

impl Glyph {
    pub fn new(character: char, position: Vec3, colour: Vec4) -> Self {
        Self {
            character,
            position,
            scale: 1.0,
            rotation: 0.0,
            colour,
            glow: 0.0,
            glow_colour: colour.truncate(),
            background: Vec4::ZERO,
        }
    }
}
