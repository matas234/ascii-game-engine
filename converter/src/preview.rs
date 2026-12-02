use std::path::Path;
use std::time::Duration;

use engine::glam::{Vec2, Vec3};
use engine::{Flipbook, Game, GlyphArt, Input, Scene, centre_bounds};

const PIXELS_PER_UNIT: f32 = 16.0;
const MAX_SIZE_PIXELS: f32 = 4096.0;
const MARGIN_UNITS: f32 = 1.0;

/// Renders the art's first frame to a PNG, framed with a small margin.
pub fn save(art: &GlyphArt, path: &Path) -> engine::image::ImageResult<()> {
    let preview = Preview::new(art);
    engine::save_snapshot(&preview, preview.size_pixels(), path)
}

struct Preview {
    flipbook: Flipbook,
    centre: Vec2,
    size_units: Vec2,
    pixels_per_unit: f32,
}

impl Preview {
    fn new(art: &GlyphArt) -> Self {
        let (minimum, maximum) = glyph_bounds(art);
        let size_units = maximum - minimum + Vec2::splat(2.0 * MARGIN_UNITS);
        let largest_side = size_units.max_element() * PIXELS_PER_UNIT;
        let shrink = (MAX_SIZE_PIXELS / largest_side).min(1.0);
        Self {
            flipbook: Flipbook::new(art.clone()),
            centre: (minimum + maximum) / 2.0,
            size_units,
            pixels_per_unit: PIXELS_PER_UNIT * shrink,
        }
    }

    fn size_pixels(&self) -> [u32; 2] {
        let size = (self.size_units * self.pixels_per_unit).ceil();
        [size.x as u32, size.y as u32]
    }
}

impl Game for Preview {
    fn update(&mut self, _step: Duration, _input: &Input) {}

    fn draw(&self, scene: &mut Scene) {
        scene.camera.centre = self.centre;
        scene.camera.pixels_per_unit = self.pixels_per_unit;
        self.flipbook.draw(scene, Vec3::ZERO, 1.0);
    }
}

/// The corners of the box around every glyph centre, padded by half a cell.
fn glyph_bounds(art: &GlyphArt) -> (Vec2, Vec2) {
    let Some((minimum, maximum)) = centre_bounds(&art.frames()[0].glyphs) else {
        return (Vec2::ZERO, Vec2::ZERO);
    };
    (minimum - Vec2::splat(0.5), maximum + Vec2::splat(0.5))
}
