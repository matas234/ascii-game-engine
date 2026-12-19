use std::path::Path;

use glam::Vec2;
use image::{ImageResult, Rgba, RgbaImage};

use super::detail::{Canvas, Rect, Stamps};
use crate::asset::{ArtGlyph, GlyphArt, centre_bounds};
use crate::colour::linear_to_srgb;
use crate::font_atlas::{BUNDLED_FONT, FontAtlas};

const PIXELS_PER_UNIT: f32 = 16.0;
const MAX_SIZE_PIXELS: f32 = 4096.0;
const MARGIN_UNITS: f32 = 1.0;
// The canvas only draws here, so its error blocks are never used.
const UNUSED_BLOCK: u32 = 16;

/// Draws the art's first frame to a PNG on a black background, without glow.
pub fn save(art: &GlyphArt, path: &Path) -> ImageResult<()> {
    render(art).save(path)
}

fn render(art: &GlyphArt) -> RgbaImage {
    let glyphs = &art.frames()[0].glyphs;
    let view = View::around(glyphs);
    let atlas = FontAtlas::build(BUNDLED_FONT);
    let box_size = view.character_box_pixels(atlas.character_width);
    let stamps = Stamps::new(&atlas, &characters_in(glyphs), box_size);
    let [width, height] = view.size_pixels();
    let blank = RgbaImage::new(width, height);
    let mut canvas = Canvas::new(&blank, 0.0, 1.0, UNUSED_BLOCK);
    for art_glyph in glyphs {
        let rect = view.glyph_rect(art_glyph, box_size);
        let glyph = &art_glyph.glyph;
        canvas.stamp(stamps.ink(glyph.character), rect, glyph.colour);
    }
    to_image(&canvas, width, height)
}

fn characters_in(glyphs: &[ArtGlyph]) -> Vec<char> {
    let mut characters: Vec<char> = glyphs
        .iter()
        .map(|art_glyph| art_glyph.glyph.character)
        .collect();
    characters.sort_unstable();
    characters.dedup();
    characters
}

fn to_image(canvas: &Canvas, width: u32, height: u32) -> RgbaImage {
    let pixels = canvas.drawn().iter().flat_map(|colour| {
        let [red, green, blue] = colour.to_array().map(linear_to_srgb);
        [red, green, blue, u8::MAX]
    });
    let bytes: Vec<u8> = pixels.collect();
    RgbaImage::from_raw(width, height, bytes)
        .unwrap_or_else(|| RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 255])))
}

/// Which part of the world the image shows, and how large it is drawn.
struct View {
    centre: Vec2,
    size_units: Vec2,
    pixels_per_unit: f32,
}

impl View {
    /// Frames the box around every glyph, with a small margin.
    fn around(glyphs: &[ArtGlyph]) -> Self {
        let (minimum, maximum) = glyph_bounds(glyphs);
        let size_units = maximum - minimum + Vec2::splat(2.0 * MARGIN_UNITS);
        let largest_side = size_units.max_element() * PIXELS_PER_UNIT;
        let shrink = (MAX_SIZE_PIXELS / largest_side).min(1.0);
        Self {
            centre: (minimum + maximum) / 2.0,
            size_units,
            pixels_per_unit: PIXELS_PER_UNIT * shrink,
        }
    }

    fn size_pixels(&self) -> [u32; 2] {
        let size = (self.size_units * self.pixels_per_unit).ceil();
        [size.x as u32, size.y as u32]
    }

    /// The character box is one unit tall and `character_width` units wide.
    fn character_box_pixels(&self, character_width: f32) -> [u32; 2] {
        let width = character_width * self.pixels_per_unit;
        [width, self.pixels_per_unit].map(|size| (size.round() as u32).max(1))
    }

    /// Where a glyph's character box lands. World y runs up and pixel y down.
    fn glyph_rect(&self, art_glyph: &ArtGlyph, [width, height]: [u32; 2]) -> Rect {
        let position = art_glyph.glyph.position;
        let top_left = self.centre - self.size_units / 2.0;
        let x = (position.x - top_left.x) * self.pixels_per_unit;
        let bottom = self.centre.y + self.size_units.y / 2.0;
        let y = (bottom - position.y) * self.pixels_per_unit;
        let left = (x - width as f32 / 2.0).round() as i32;
        let top = (y - height as f32 / 2.0).round() as i32;
        Rect::new(left, top, [width, height])
    }
}

/// The corners of the box around every glyph centre, padded by half a cell.
fn glyph_bounds(glyphs: &[ArtGlyph]) -> (Vec2, Vec2) {
    let Some((minimum, maximum)) = centre_bounds(glyphs) else {
        return (Vec2::ZERO, Vec2::ZERO);
    };
    (minimum - Vec2::splat(0.5), maximum + Vec2::splat(0.5))
}

#[cfg(test)]
mod tests {
    use glam::{Vec3, Vec4};

    use super::*;
    use crate::asset::ArtFrame;
    use crate::glyph::Glyph;
    use std::time::Duration;

    fn art_of(glyphs: Vec<Glyph>) -> GlyphArt {
        let glyphs = glyphs
            .into_iter()
            .zip(1..)
            .map(|(glyph, id)| ArtGlyph { id, glyph })
            .collect();
        let duration = Duration::from_secs(1);
        GlyphArt::from_frames(vec![ArtFrame { duration, glyphs }]).unwrap()
    }

    #[test]
    fn a_white_block_draws_white_pixels_at_its_position() {
        let block = Glyph::new('█', Vec3::new(0.0, 0.5, 0.0), Vec4::ONE);
        let image = render(&art_of(vec![block]));
        let [width, height] = [image.width(), image.height()];
        assert_eq!(image.get_pixel(width / 2, height / 2).0, [255; 4]);
        assert_eq!(image.get_pixel(0, 0).0, [0, 0, 0, 255]);
    }

    #[test]
    fn higher_glyphs_are_drawn_higher_in_the_image() {
        let colour = Vec4::ONE;
        let low = Glyph::new('█', Vec3::new(0.0, 0.0, 0.0), colour);
        let high = Glyph::new('█', Vec3::new(0.0, 5.0, 0.0), colour);
        let image = render(&art_of(vec![low, high]));
        let lit_rows: Vec<u32> = (0..image.height())
            .filter(|&y| image.get_pixel(image.width() / 2, y).0[0] > 128)
            .collect();
        let (first, last) = (lit_rows[0], lit_rows[lit_rows.len() - 1]);
        assert!(last - first > 4 * PIXELS_PER_UNIT as u32);
        assert!(image.height() > last);
    }
}
