use std::time::Duration;

use engine::glam::{Vec3, Vec4};
use engine::{Game, Glyph, Input, Scene};

const PIXELS_PER_UNIT: f32 = 12.0;
const COLUMNS: usize = 234;
const ROWS: usize = 60;
const GLOWING_EVERY: usize = 10;
const CHARACTERS: [char; 16] = [
    '@', '#', '%', '&', '*', '+', '=', ':', '░', '▒', '▓', '█', '≈', '/', '\\', 'o',
];

/// Fills the screen with layers of 12 px glyphs that rotate every frame, to measure
/// frame time at a given glyph count.
pub struct Stress {
    glyph_count: usize,
    seconds: f32,
}

impl Stress {
    pub fn new(glyph_count: usize) -> Self {
        Self {
            glyph_count,
            seconds: 0.0,
        }
    }
}

impl Game for Stress {
    fn update(&mut self, step: Duration, _input: &Input) {
        self.seconds += step.as_secs_f32();
    }

    fn draw(&self, scene: &mut Scene) {
        scene.camera.pixels_per_unit = PIXELS_PER_UNIT;
        let character_width = scene.character_width();
        for index in 0..self.glyph_count {
            scene.push(self.glyph(index, character_width));
        }
    }
}

impl Stress {
    fn glyph(&self, index: usize, character_width: f32) -> Glyph {
        let hash = (index as u32).wrapping_mul(2_654_435_761);
        let character = CHARACTERS[hash as usize % CHARACTERS.len()];
        let mut glyph = Glyph::new(
            character,
            grid_position(index, character_width),
            colour(hash),
        );
        glyph.rotation = (self.seconds + index as f32 * 0.1).sin() * 0.3;
        if index.is_multiple_of(GLOWING_EVERY) {
            glyph.glow = 1.0;
        }
        glyph
    }
}

/// Each full screen of glyphs is one layer. Later layers sit half a cell further on.
fn grid_position(index: usize, character_width: f32) -> Vec3 {
    let per_layer = COLUMNS * ROWS;
    let layer = (index / per_layer) as f32;
    let column = (index % per_layer % COLUMNS) as f32 - COLUMNS as f32 / 2.0;
    let row = (index % per_layer / COLUMNS) as f32 - ROWS as f32 / 2.0;
    let x = (column + layer * 0.5) * character_width;
    Vec3::new(x, row + layer * 0.5, layer)
}

fn colour(hash: u32) -> Vec4 {
    let channel = |shift: u32| 0.3 + f32::from((hash >> shift) as u8) / 255.0 * 0.7;
    Vec4::new(channel(8), channel(16), channel(24), 1.0)
}
