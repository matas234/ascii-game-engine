use engine::ArtFrame;
use engine::glam::Vec2;

/// The topmost glyph whose box contains `point`. Glyphs later in a frame draw on
/// top, so the search runs from the end.
pub fn glyph_at(frame: &ArtFrame, point: Vec2, character_width: f32) -> Option<usize> {
    frame.glyphs.iter().rposition(|art_glyph| {
        let glyph = &art_glyph.glyph;
        let half_size = Vec2::new(character_width, 1.0) * glyph.scale / 2.0;
        let offset = (point - glyph.position.truncate()).abs();
        offset.x <= half_size.x && offset.y <= half_size.y
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use engine::glam::{Vec3, Vec4};
    use engine::{ArtGlyph, Glyph};

    use super::*;

    fn frame(positions: &[Vec3]) -> ArtFrame {
        let glyphs = positions
            .iter()
            .zip(1..)
            .map(|(&position, id)| ArtGlyph {
                id,
                glyph: Glyph::new('a', position, Vec4::ONE),
            })
            .collect();
        ArtFrame {
            duration: Duration::from_millis(100),
            glyphs,
        }
    }

    #[test]
    fn picks_the_glyph_under_the_point() {
        let frame = frame(&[Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)]);
        assert_eq!(glyph_at(&frame, Vec2::new(0.9, 0.4), 0.5), Some(1));
        assert_eq!(glyph_at(&frame, Vec2::new(0.5, 0.0), 0.5), None);
        assert_eq!(glyph_at(&frame, Vec2::new(0.0, 0.6), 0.5), None);
    }

    #[test]
    fn picks_the_glyph_drawn_on_top() {
        let frame = frame(&[Vec3::ZERO, Vec3::new(0.1, 0.0, 2.0)]);
        assert_eq!(glyph_at(&frame, Vec2::ZERO, 0.5), Some(1));
    }
}
