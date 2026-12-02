use std::time::Duration;

use glam::Vec3;

use crate::asset::{ArtFrame, GlyphArt};
use crate::scene::Scene;

/// Plays the frames of glyph art in a loop.
pub struct Flipbook {
    art: GlyphArt,
    elapsed: Duration,
}

impl Flipbook {
    pub fn new(art: GlyphArt) -> Self {
        Self {
            art,
            elapsed: Duration::ZERO,
        }
    }

    pub fn update(&mut self, delta: Duration) {
        let loop_length = self.art.frames().iter().map(|frame| frame.duration).sum();
        self.elapsed = wrap(self.elapsed + delta, loop_length);
    }

    pub fn current_frame(&self) -> &ArtFrame {
        let frames = self.art.frames();
        let mut remaining = self.elapsed;
        for frame in frames {
            if remaining < frame.duration {
                return frame;
            }
            remaining -= frame.duration;
        }
        &frames[frames.len() - 1]
    }

    /// Draws the current frame with its pivot at `position`. Scale does not change
    /// the glyphs' z, so layering stays the same at any size.
    pub fn draw(&self, scene: &mut Scene, position: Vec3, scale: f32) {
        for art_glyph in &self.current_frame().glyphs {
            let mut glyph = art_glyph.glyph;
            let offset = glyph.position;
            glyph.position =
                position + Vec3::new(offset.x * scale, offset.y * scale, offset.z);
            glyph.scale *= scale;
            scene.push(glyph);
        }
    }
}

fn wrap(elapsed: Duration, loop_length: Duration) -> Duration {
    let nanoseconds = elapsed.as_nanos() % loop_length.as_nanos();
    Duration::from_nanos(nanoseconds as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO_FRAMES: &str = r##"{ "version": 1, "frames": [
        { "duration_ms": 100, "glyphs": [
            { "id": 1, "char": "a", "pos": [1, 2, 3], "colour": "#ffffff" } ] },
        { "duration_ms": 300, "glyphs": [
            { "id": 1, "char": "b", "pos": [1, 2, 3], "colour": "#ffffff" } ] }
    ] }"##;

    fn flipbook() -> Flipbook {
        Flipbook::new(GlyphArt::parse(TWO_FRAMES).unwrap())
    }

    fn current_character(flipbook: &Flipbook) -> char {
        flipbook.current_frame().glyphs[0].glyph.character
    }

    #[test]
    fn advances_through_frames_and_loops() {
        let mut flipbook = flipbook();
        assert_eq!(current_character(&flipbook), 'a');
        flipbook.update(Duration::from_millis(150));
        assert_eq!(current_character(&flipbook), 'b');
        flipbook.update(Duration::from_millis(300));
        assert_eq!(current_character(&flipbook), 'a');
    }

    #[test]
    fn draws_relative_to_position_and_scale() {
        let mut scene = Scene::new(0.5, [640, 480]);
        flipbook().draw(&mut scene, Vec3::new(10.0, 0.0, 1.0), 2.0);
        let glyph = scene.glyphs()[0];
        assert_eq!(glyph.position, Vec3::new(12.0, 4.0, 4.0));
        assert_eq!(glyph.scale, 2.0);
    }
}
