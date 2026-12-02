use std::time::Duration;

use engine::glam::{Vec3, Vec4};
use engine::{ArtFrame, ArtGlyph, Glyph};

/// A 100 ms frame of white glyphs, with ids counting from 1.
pub fn frame(glyphs: &[(char, Vec3)]) -> ArtFrame {
    let glyphs = glyphs
        .iter()
        .zip(1..)
        .map(|(&(character, position), id)| ArtGlyph {
            id,
            glyph: Glyph::new(character, position, Vec4::ONE),
        })
        .collect();
    ArtFrame {
        duration: Duration::from_millis(100),
        glyphs,
    }
}
