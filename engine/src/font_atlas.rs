use std::collections::HashMap;
use std::ops::{Range, RangeInclusive};

use fdsm::bezier::scanline::FillRule;
use fdsm::correct_error::{ErrorCorrectionConfig, correct_error_mtsdf};
use fdsm::generate::generate_mtsdf;
use fdsm::render::correct_sign_mtsdf;
use fdsm::shape::Shape;
use fdsm::transform::Transform;
use image::Rgba32FImage;
use nalgebra::{Affine2, Similarity2, Vector2};
use ttf_parser::{Face, Rect};

pub const BUNDLED_FONT: &[u8] =
    include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
pub const DISTANCE_RANGE: f64 = 4.0;
pub const ATLAS_COLUMNS: u32 = 32;
const TEXELS_PER_UNIT: f64 = 48.0;
const CORNER_ANGLE_SINE: f64 = 0.03;
const EDGE_COLOURING_SEED: u64 = 69441337420;
const FALLBACK_CHARACTER: char = '?';

const CHARACTER_RANGES: [RangeInclusive<char>; 6] = [
    ' '..='~',
    '\u{a1}'..='\u{ff}',
    '\u{2010}'..='\u{2027}',
    '\u{2190}'..='\u{21ff}',
    '\u{2200}'..='\u{22ff}',
    '\u{2500}'..='\u{25ff}',
];

/// Multi-channel signed distance fields for every supported character in a font,
/// packed into a grid of equal cells. Within a cell, row 0 is the bottom. Alpha holds
/// the true distance, which the shader uses to remove stray MSDF lines.
///
/// A cell is large enough for the ink of every supported character, so glyphs that
/// reach past the ascender or descender are never cut off. The character box (one
/// advance wide, ascender to descender tall) sits inside it.
pub struct FontAtlas {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub cell_texels: [u32; 2],
    pub character_width: f32,
    indices: HashMap<char, u32>,
    metrics: CellMetrics,
}

impl FontAtlas {
    pub fn build(font_data: &[u8]) -> Self {
        let face = Face::parse(font_data, 0).expect("bundled font is a valid TTF");
        let characters = supported_characters(&face);
        let metrics = CellMetrics::new(&face, &characters);
        let rows = (characters.len() as u32).div_ceil(ATLAS_COLUMNS);
        let width = ATLAS_COLUMNS * metrics.width;
        let height = rows * metrics.height;
        let mut pixels = vec![0; (width * height * 4) as usize];
        for (index, &character) in characters.iter().enumerate() {
            let cell = render_cell(&face, character, &metrics);
            copy_cell(&mut pixels, width, &cell, index as u32);
        }
        Self {
            pixels,
            width,
            height,
            cell_texels: [metrics.width, metrics.height],
            character_width: (metrics.advance / metrics.character_height()) as f32,
            indices: index_characters(&characters),
            metrics,
        }
    }

    pub fn index_of(&self, character: char) -> u32 {
        self.indices
            .get(&character)
            .or_else(|| self.indices.get(&FALLBACK_CHARACTER))
            .copied()
            .unwrap_or(0)
    }

    pub fn contains(&self, character: char) -> bool {
        self.indices.contains_key(&character)
    }

    /// The fraction of the character box that the character's ink covers, or
    /// `None` if the font lacks the character.
    pub fn ink_coverage(&self, character: char) -> Option<f32> {
        Some(self.ink_grid(character, [1, 1])?[0])
    }

    /// The character box split into `columns` x `rows` parts, with the share of
    /// each part that the ink covers. Parts are listed row by row from the top,
    /// like the pixels of an image. `None` if the font lacks the character.
    pub fn ink_grid(
        &self,
        character: char,
        [columns, rows]: [u32; 2],
    ) -> Option<Vec<f32>> {
        let index = *self.indices.get(&character)?;
        let (box_columns, box_rows) = self.character_box_texels();
        let mut inked = vec![0_u32; (columns * rows) as usize];
        let mut texels = vec![0_u32; inked.len()];
        for row in box_rows.clone() {
            let part_row = part(box_rows.end - 1 - row, box_rows.len(), rows);
            for column in box_columns.clone() {
                let part_column =
                    part(column - box_columns.start, box_columns.len(), columns);
                let part_index = (part_row * columns + part_column) as usize;
                texels[part_index] += 1;
                inked[part_index] += u32::from(self.is_inked(index, column, row));
            }
        }
        let shares = inked.iter().zip(&texels);
        Some(
            shares
                .map(|(&ink, &all)| ink as f32 / all.max(1) as f32)
                .collect(),
        )
    }

    /// Texel columns and rows of the character box within a cell. Row 0 is the
    /// bottom.
    fn character_box_texels(&self) -> (Range<u32>, Range<u32>) {
        let [width, height] = self.cell_texels.map(|texels| texels as f32);
        let [left, bottom, right, top] = self.character_box();
        let columns = (left * width) as u32..(right * width) as u32;
        let rows = (bottom * height) as u32..(top * height) as u32;
        (columns, rows)
    }

    /// Alpha holds the true distance, and 0.5 is the outline.
    fn is_inked(&self, index: u32, column: u32, row: u32) -> bool {
        let [width, height] = self.cell_texels;
        let x = (index % ATLAS_COLUMNS) * width + column;
        let y = (index / ATLAS_COLUMNS) * height + row;
        self.pixels[((y * self.width + x) * 4 + 3) as usize] >= 128
    }

    /// Size of one cell in world units.
    pub fn cell_world_size(&self) -> [f32; 2] {
        self.cell_texels
            .map(|texels| texels_to_world(f64::from(texels)))
    }

    /// Centre of the character box, in world units from the cell's bottom-left.
    pub fn anchor(&self) -> [f32; 2] {
        let [left, bottom, right, top] = self.metrics.character_box_texels();
        [(left + right) / 2.0, (bottom + top) / 2.0].map(texels_to_world)
    }

    /// The character box as fractions of the cell: left, bottom, right, top.
    pub fn character_box(&self) -> [f32; 4] {
        let [width, height] = self.cell_texels.map(f64::from);
        let [left, bottom, right, top] = self.metrics.character_box_texels();
        [left / width, bottom / height, right / width, top / height]
            .map(|value| value as f32)
    }
}

/// Which of `parts` equal parts of a span `length` long holds `offset`.
fn part(offset: u32, length: usize, parts: u32) -> u32 {
    (u64::from(offset) * u64::from(parts) / length as u64) as u32
}

fn texels_to_world(texels: f64) -> f32 {
    (texels / TEXELS_PER_UNIT) as f32
}

struct CellMetrics {
    width: u32,
    height: u32,
    font_units_per_texel: f64,
    ink: Rect,
    advance: f64,
    ascender: f64,
    descender: f64,
}

impl CellMetrics {
    fn new(face: &Face, characters: &[char]) -> Self {
        let ascender = f64::from(face.ascender());
        let descender = f64::from(face.descender());
        let font_units_per_texel = (ascender - descender) / TEXELS_PER_UNIT;
        let ink = ink_bounds(face, characters);
        let margin = 2.0 * DISTANCE_RANGE;
        let ink_width = f64::from(ink.x_max) - f64::from(ink.x_min);
        let ink_height = f64::from(ink.y_max) - f64::from(ink.y_min);
        Self {
            width: (ink_width / font_units_per_texel + margin).ceil() as u32,
            height: (ink_height / font_units_per_texel + margin).ceil() as u32,
            font_units_per_texel,
            ink,
            advance: monospace_advance(face),
            ascender,
            descender,
        }
    }

    fn character_height(&self) -> f64 {
        self.ascender - self.descender
    }

    /// Where the font's origin (pen position on the baseline) lands in the cell.
    fn origin_texels(&self) -> [f64; 2] {
        [self.ink.x_min, self.ink.y_min].map(|minimum| {
            DISTANCE_RANGE - f64::from(minimum) / self.font_units_per_texel
        })
    }

    fn character_box_texels(&self) -> [f64; 4] {
        let [origin_x, origin_y] = self.origin_texels();
        let to_texels = |font_units: f64| font_units / self.font_units_per_texel;
        [
            origin_x,
            origin_y + to_texels(self.descender),
            origin_x + to_texels(self.advance),
            origin_y + to_texels(self.ascender),
        ]
    }

    fn font_to_cell(&self) -> Affine2<f64> {
        let [origin_x, origin_y] = self.origin_texels();
        let translation = Vector2::new(origin_x, origin_y);
        let scaling = 1.0 / self.font_units_per_texel;
        nalgebra::convert(Similarity2::new(translation, 0.0, scaling))
    }
}

fn monospace_advance(face: &Face) -> f64 {
    face.glyph_index('M')
        .and_then(|glyph| face.glyph_hor_advance(glyph))
        .map(f64::from)
        .expect("bundled font has an advance width for 'M'")
}

/// The smallest rectangle holding the ink of every character, and the character box.
fn ink_bounds(face: &Face, characters: &[char]) -> Rect {
    let character_box = Rect {
        x_min: 0,
        y_min: face.descender(),
        x_max: monospace_advance(face) as i16,
        y_max: face.ascender(),
    };
    characters
        .iter()
        .filter_map(|&character| face.glyph_index(character))
        .filter_map(|glyph| face.glyph_bounding_box(glyph))
        .fold(character_box, union)
}

fn union(first: Rect, second: Rect) -> Rect {
    Rect {
        x_min: first.x_min.min(second.x_min),
        y_min: first.y_min.min(second.y_min),
        x_max: first.x_max.max(second.x_max),
        y_max: first.y_max.max(second.y_max),
    }
}

fn supported_characters(face: &Face) -> Vec<char> {
    CHARACTER_RANGES
        .iter()
        .cloned()
        .flatten()
        .filter(|&character| face.glyph_index(character).is_some())
        .collect()
}

fn index_characters(characters: &[char]) -> HashMap<char, u32> {
    characters
        .iter()
        .enumerate()
        .map(|(index, &character)| (character, index as u32))
        .collect()
}

fn render_cell(face: &Face, character: char, metrics: &CellMetrics) -> Rgba32FImage {
    let mut cell = Rgba32FImage::new(metrics.width, metrics.height);
    let outline = face
        .glyph_index(character)
        .and_then(|glyph| fdsm_ttf_parser::load_shape_from_face(face, glyph));
    let Some(mut shape) = outline else {
        return cell;
    };
    shape.transform(&metrics.font_to_cell());
    let coloured =
        Shape::edge_coloring_simple(shape, CORNER_ANGLE_SINE, EDGE_COLOURING_SEED);
    let prepared = coloured.prepare();
    generate_mtsdf(&prepared, DISTANCE_RANGE, &mut cell);
    let config = ErrorCorrectionConfig::default();
    correct_error_mtsdf(&mut cell, &coloured, &prepared, DISTANCE_RANGE, &config);
    correct_sign_mtsdf(&mut cell, &prepared, FillRule::Nonzero);
    cell
}

fn copy_cell(pixels: &mut [u8], atlas_width: u32, cell: &Rgba32FImage, index: u32) {
    let origin_x = (index % ATLAS_COLUMNS) * cell.width();
    let origin_y = (index / ATLAS_COLUMNS) * cell.height();
    for (x, y, pixel) in cell.enumerate_pixels() {
        let offset = (((origin_y + y) * atlas_width + origin_x + x) * 4) as usize;
        let channels = pixel
            .0
            .map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8);
        pixels[offset..offset + 4].copy_from_slice(&channels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FONT: &[u8] = BUNDLED_FONT;

    #[test]
    fn covers_the_characters_the_readme_promises() {
        let atlas = FontAtlas::build(FONT);
        for character in "Az09~─│┌┐░▒▓█▀▄≈·•".chars() {
            assert!(atlas.contains(character), "missing {character:?}");
        }
    }

    #[test]
    fn denser_characters_cover_more_ink() {
        let atlas = FontAtlas::build(FONT);
        let coverage = |character| atlas.ink_coverage(character).unwrap();
        assert_eq!(coverage(' '), 0.0);
        assert!(coverage('.') < coverage(':'));
        assert!(coverage(':') < coverage('@'));
        assert!(coverage('░') < coverage('▓'));
        assert!(coverage('█') > 0.9);
        assert_eq!(atlas.ink_coverage('\u{1f600}'), None);
    }

    #[test]
    fn ink_grid_rows_run_from_the_top() {
        let atlas = FontAtlas::build(FONT);
        let grid = |character| atlas.ink_grid(character, [3, 3]).unwrap();
        let underscore = grid('_');
        assert!(underscore[7] > underscore[1], "{underscore:?}");
        let bar = grid('|');
        assert!(bar[4] > bar[3] && bar[4] > bar[5], "{bar:?}");
        let slash = grid('/');
        assert!(slash[2] > slash[0] && slash[6] > slash[8], "{slash:?}");
    }

    #[test]
    fn unknown_characters_fall_back_to_question_mark() {
        let atlas = FontAtlas::build(FONT);
        assert_eq!(atlas.index_of('\u{1f600}'), atlas.index_of('?'));
    }

    #[test]
    fn character_box_fits_inside_the_cell() {
        let atlas = FontAtlas::build(FONT);
        let [left, bottom, right, top] = atlas.character_box();
        assert!(0.0 <= left && left < right && right <= 1.0);
        assert!(0.0 <= bottom && bottom < top && top <= 1.0);
    }
}
