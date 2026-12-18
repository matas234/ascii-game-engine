mod detail;
mod edge;
pub mod preview;
mod shape;

use std::fmt;
use std::ops::Range;
use std::time::Duration;

use glam::Vec3;
use image::RgbaImage;

use crate::asset::{ArtFrame, ArtGlyph, GlyphArt};
use crate::colour::linear_rgba;
use crate::font_atlas::{BUNDLED_FONT, FontAtlas};
use crate::glyph::Glyph;
use detail::{Stamps, add_detail, base_canvas};
use edge::add_edges;
use shape::{ShapeMatcher, brightness_grid};

const PIXELS_PER_DEFAULT_COLUMN: u32 = 4;
const MAX_DEFAULT_COLUMNS: u32 = 320;
// Each kind of glyph has its own layer, written in this order: a glyph's z is
// its layer.
const BASE_LAYER: f32 = 0.0;
const EDGE_LAYER: f32 = 1.0;
const DETAIL_LAYER: f32 = 2.0;
// Cells more transparent than this count as empty.
const MIN_VISIBLE_ALPHA: f32 = 0.05;
const STILL_FRAME: Duration = Duration::from_secs(1);
// Cells brighter than this start to glow, reaching full glow at full brightness.
const GLOW_START: f32 = 0.6;
// Stronger glow on large bright areas stacks into white blobs.
const DEFAULT_GLOW: f32 = 0.6;

pub struct ConvertOptions {
    /// Width of the art in characters.
    pub columns: u32,
    /// Height of the art in characters. Without it, the rows follow the
    /// image's shape. Set it when the image was drawn to fit a grid of cells.
    pub rows: Option<u32>,
    /// Characters to choose from. Space is always added.
    pub characters: String,
    /// From 0 to 1. At 0 a glyph keeps its cell's dark colour as well as getting
    /// a sparse character, so dark areas are dimmed twice. At 1 the colour is at
    /// full brightness and only the character shows how dark the cell is.
    pub brighten: f32,
    /// Glow strength for the brightest cells. Cells below 60% brightness do not
    /// glow. 0 turns glow off.
    pub glow: f32,
    pub matching: Matching,
    /// The most glyphs to add off the grid, on layers above the base, where
    /// the base layer misses detail. 0 adds none.
    pub detail: u32,
    /// How many line characters to add along edges in the image, on z = 1.
    pub edges: u32,
}

/// How a cell's character is chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Matching {
    /// By how much ink the character has: shading without shapes.
    Density,
    /// By how much the character's ink pattern looks like the cell, so edges
    /// become `/`, `|` or `_`.
    Shape,
}

impl ConvertOptions {
    /// Printable ASCII, one column per 4 pixels, at most 320 columns.
    pub fn for_image(image: &RgbaImage) -> Self {
        Self {
            columns: (image.width() / PIXELS_PER_DEFAULT_COLUMN)
                .clamp(1, MAX_DEFAULT_COLUMNS),
            rows: None,
            characters: (' '..='~').collect(),
            brighten: 0.0,
            glow: DEFAULT_GLOW,
            matching: Matching::Density,
            detail: 0,
            edges: 0,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum ConvertError {
    EmptyImage,
    MissingCharacter(char),
}

/// Turns an image into one frame of glyph art: a base layer of glyphs centred on a
/// grid of character cells, with the pivot at the image's bottom centre.
///
/// Each glyph takes its cell's average colour and alpha. `options.matching` picks
/// the character, and `options.brighten` sets how much darkness the colour
/// keeps.
pub fn convert_image(
    image: &RgbaImage,
    options: &ConvertOptions,
) -> Result<GlyphArt, ConvertError> {
    if image.width() == 0 || image.height() == 0 {
        return Err(ConvertError::EmptyImage);
    }
    let atlas = FontAtlas::build(BUNDLED_FONT);
    let candidates = candidates(&atlas, &options.characters)?;
    let matcher = Matcher::new(&atlas, options.matching, &candidates);
    let grid = CellGrid::new(image, options, atlas.character_width);
    let base = base_layer(image, &grid, &matcher);
    let (edges, detail) =
        upper_layers(image, &grid, &atlas, &candidates, &base, options);
    let base = base.into_iter().map(|base_glyph| base_glyph.glyph);
    Ok(still_art(base.chain(edges).chain(detail)))
}

fn base_layer(image: &RgbaImage, grid: &CellGrid, matcher: &Matcher) -> Vec<BaseGlyph> {
    grid.cells()
        .filter_map(|(column, row)| {
            let glyph = grid.glyph(image, matcher, column, row)?;
            Some(BaseGlyph { column, row, glyph })
        })
        .collect()
}

/// The edge and detail layers, fitted to what the base layer draws.
fn upper_layers(
    image: &RgbaImage,
    grid: &CellGrid,
    atlas: &FontAtlas,
    candidates: &[char],
    base: &[BaseGlyph],
    options: &ConvertOptions,
) -> (Vec<Glyph>, Vec<Glyph>) {
    if options.edges == 0 && options.detail == 0 {
        return (Vec::new(), Vec::new());
    }
    let stamps = Stamps::new(atlas, candidates, grid.stamp_size());
    let mut canvas = base_canvas(image, grid, &stamps, base);
    let edges = add_edges(image, &mut canvas, grid, &stamps, atlas, options.edges);
    let detail = add_detail(&mut canvas, grid, &stamps, options.detail);
    (edges, detail)
}

/// One still frame of the glyphs, with ids counting from 1.
fn still_art(glyphs: impl Iterator<Item = Glyph>) -> GlyphArt {
    let glyphs = glyphs
        .zip(1..)
        .map(|(glyph, id)| ArtGlyph { id, glyph })
        .collect();
    let frame = ArtFrame {
        duration: STILL_FRAME,
        glyphs,
    };
    GlyphArt::from_frames(vec![frame]).expect("one frame longer than zero")
}

/// A glyph of the base layer and the cell it fills.
struct BaseGlyph {
    column: u32,
    row: u32,
    glyph: Glyph,
}

enum Matcher {
    Density(CharacterRamp),
    Shape(ShapeMatcher),
}

impl Matcher {
    fn new(atlas: &FontAtlas, matching: Matching, candidates: &[char]) -> Self {
        match matching {
            Matching::Density => Self::Density(CharacterRamp::new(atlas, candidates)),
            Matching::Shape => Self::Shape(ShapeMatcher::new(atlas, candidates)),
        }
    }

    fn pick(
        &self,
        image: &RgbaImage,
        pixels: &CellPixels,
        sample: &CellSample,
    ) -> Option<char> {
        match self {
            Self::Density(ramp) => ramp.closest(sample.colour.max_element()),
            Self::Shape(shapes) => {
                let grid = brightness_grid(image, &pixels.xs, &pixels.ys, sample.alpha);
                shapes.closest(&grid)
            }
        }
    }
}

/// The characters to choose from, plus space.
fn candidates(atlas: &FontAtlas, characters: &str) -> Result<Vec<char>, ConvertError> {
    characters
        .chars()
        .chain([' '])
        .map(|character| match atlas.contains(character) {
            true => Ok(character),
            false => Err(ConvertError::MissingCharacter(character)),
        })
        .collect()
}

/// Candidate characters and their ink coverage, scaled so the densest is 1.
struct CharacterRamp {
    entries: Vec<(char, f32)>,
}

impl CharacterRamp {
    fn new(atlas: &FontAtlas, characters: &[char]) -> Self {
        let mut entries: Vec<(char, f32)> = characters
            .iter()
            .map(|&character| {
                let coverage = atlas.ink_coverage(character);
                (character, coverage.expect("candidates are in the font"))
            })
            .collect();
        let densest = entries.iter().map(|entry| entry.1).fold(0.0, f32::max);
        if densest > 0.0 {
            entries.iter_mut().for_each(|entry| entry.1 /= densest);
        }
        Self { entries }
    }

    /// `None` when the closest match has no ink.
    fn closest(&self, brightness: f32) -> Option<char> {
        let distance = |entry: &&(char, f32)| (entry.1 - brightness).abs();
        let &(character, coverage) = self
            .entries
            .iter()
            .min_by(|first, second| distance(first).total_cmp(&distance(second)))?;
        (coverage > 0.0).then_some(character)
    }
}

/// Splits the image into cells shaped like the font's character box.
struct CellGrid {
    columns: u32,
    rows: u32,
    cell_width: f32,
    cell_height: f32,
    character_width: f32,
    brighten: f32,
    glow: f32,
}

impl CellGrid {
    fn new(image: &RgbaImage, options: &ConvertOptions, character_width: f32) -> Self {
        let columns = options.columns.clamp(1, image.width());
        let cell_width = image.width() as f32 / columns as f32;
        let ideal_rows = image.height() as f32 * character_width / cell_width;
        let rows = options
            .rows
            .unwrap_or(ideal_rows.round() as u32)
            .clamp(1, image.height());
        Self {
            columns,
            rows,
            cell_width,
            cell_height: image.height() as f32 / rows as f32,
            character_width,
            brighten: options.brighten,
            glow: options.glow,
        }
    }

    /// Row 0 is the top of the image.
    fn cells(&self) -> impl Iterator<Item = (u32, u32)> + use<> {
        let columns = self.columns;
        (0..self.rows)
            .flat_map(move |row| (0..columns).map(move |column| (column, row)))
    }

    fn glyph(
        &self,
        image: &RgbaImage,
        matcher: &Matcher,
        column: u32,
        row: u32,
    ) -> Option<Glyph> {
        let pixels = CellPixels {
            xs: pixel_span(column, self.cell_width),
            ys: pixel_span(row, self.cell_height),
        };
        let sample = CellSample::average(image, &pixels);
        if sample.alpha < MIN_VISIBLE_ALPHA {
            return None;
        }
        let peak = sample.colour.max_element();
        let character = matcher.pick(image, &pixels, &sample)?;
        let kept = kept_darkness(peak, self.brighten);
        let colour = (sample.colour / peak * kept).extend(sample.alpha);
        let mut glyph = Glyph::new(character, self.position(column, row), colour);
        glyph.glow = glow_for(peak, self.glow);
        Some(glyph)
    }

    /// The cell's centre in world units.
    fn position(&self, column: u32, row: u32) -> Vec3 {
        let x = (column as f32 + 0.5) * self.cell_width;
        let y = (row as f32 + 0.5) * self.cell_height;
        self.pixel_to_world(x, y, BASE_LAYER)
    }

    /// A point in image pixels in world units, relative to the bottom-centre
    /// pivot. The image's rows run downwards and world y runs upwards, so this
    /// flips y.
    fn pixel_to_world(&self, x: f32, y: f32, z: f32) -> Vec3 {
        let column = x / self.cell_width - self.columns as f32 / 2.0;
        let row = y / self.cell_height;
        Vec3::new(column * self.character_width, self.rows as f32 - row, z)
    }

    fn cell_top_left(&self, column: u32, row: u32) -> [i32; 2] {
        let x = (column as f32 * self.cell_width).round() as i32;
        let y = (row as f32 * self.cell_height).round() as i32;
        [x, y]
    }

    /// A cell's size in whole pixels, for drawing glyphs on the image.
    fn stamp_size(&self) -> [u32; 2] {
        [self.cell_width, self.cell_height].map(|size| (size.round() as u32).max(1))
    }
}

fn glow_for(brightness: f32, full_glow: f32) -> f32 {
    let above_start = (brightness - GLOW_START) / (1.0 - GLOW_START);
    above_start.clamp(0.0, 1.0) * full_glow
}

/// The pixels whose centres fall inside cell `index`.
fn pixel_span(index: u32, cell_size: f32) -> Range<u32> {
    let start = (index as f32 * cell_size).round() as u32;
    let end = ((index + 1) as f32 * cell_size).round() as u32;
    start..end.max(start + 1)
}

/// The pixels of one cell.
struct CellPixels {
    xs: Range<u32>,
    ys: Range<u32>,
}

/// A cell's average linear colour, weighted by alpha, and its average alpha.
struct CellSample {
    colour: Vec3,
    alpha: f32,
}

impl CellSample {
    fn average(image: &RgbaImage, pixels: &CellPixels) -> Self {
        let CellPixels { xs, ys } = pixels;
        let pixel_count = (xs.len() * ys.len()) as f32;
        let (weighted_colour, total_alpha) = points(xs.clone(), ys.clone())
            .map(|(x, y)| linear_rgba(image.get_pixel(x, y).0))
            .fold((Vec3::ZERO, 0.0), |(colour, alpha), pixel| {
                (colour + pixel.truncate() * pixel.w, alpha + pixel.w)
            });
        let colour = if total_alpha > 0.0 {
            weighted_colour / total_alpha
        } else {
            Vec3::ZERO
        };
        Self {
            colour,
            alpha: total_alpha / pixel_count,
        }
    }
}

/// Every (x, y) in the box, row by row.
fn points(xs: Range<u32>, ys: Range<u32>) -> impl Iterator<Item = (u32, u32)> {
    ys.flat_map(move |y| xs.clone().map(move |x| (x, y)))
}

/// How much of a colour's darkness its glyph keeps, for a colour whose
/// brightest channel is `peak`. See `ConvertOptions::brighten`.
fn kept_darkness(peak: f32, brighten: f32) -> f32 {
    peak.powf(1.0 - brighten.clamp(0.0, 1.0))
}

impl fmt::Display for ConvertError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::EmptyImage => write!(formatter, "the image has no pixels"),
            Self::MissingCharacter(character) => {
                write!(formatter, "the font has no {character:?}")
            }
        }
    }
}

impl std::error::Error for ConvertError {}

#[cfg(test)]
mod tests {
    use glam::Vec4;
    use image::Rgba;

    use super::*;

    const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
    const CLEAR: Rgba<u8> = Rgba([0, 0, 0, 0]);

    /// A 6 x 26 image is two rows of one column: the cell is about 0.45 units wide.
    fn two_cells(top: Rgba<u8>, bottom: Rgba<u8>) -> RgbaImage {
        RgbaImage::from_fn(6, 26, |_, y| if y < 13 { top } else { bottom })
    }

    /// Density matching with no glow and no layers above the base.
    fn density_options(
        columns: u32,
        characters: &str,
        brighten: f32,
    ) -> ConvertOptions {
        ConvertOptions {
            columns,
            rows: None,
            characters: characters.to_owned(),
            brighten,
            glow: 0.0,
            matching: Matching::Density,
            detail: 0,
            edges: 0,
        }
    }

    #[test]
    fn rows_can_be_set_instead_of_following_the_image() {
        let image = RgbaImage::from_pixel(40, 40, Rgba([255, 255, 255, 255]));
        let mut options = density_options(4, "#", 1.0);
        options.rows = Some(10);
        let art = convert_image(&image, &options).unwrap();
        assert_eq!(art.frames()[0].glyphs.len(), 40);
    }

    fn convert(image: &RgbaImage, columns: u32, characters: &str) -> Vec<ArtGlyph> {
        let options = density_options(columns, characters, 1.0);
        let art = convert_image(image, &options).unwrap();
        art.frames()[0].glyphs.clone()
    }

    #[test]
    fn brightness_picks_the_character_and_the_top_row_is_highest() {
        let grey = Rgba([128, 128, 128, 255]);
        let glyphs = convert(&two_cells(WHITE, grey), 1, "░▒▓█");
        let characters: Vec<char> = glyphs.iter().map(|g| g.glyph.character).collect();
        assert_eq!(characters, ['█', '░']);
        assert_eq!(glyphs[0].glyph.position, Vec3::new(0.0, 1.5, 0.0));
        assert_eq!(glyphs[1].glyph.position, Vec3::new(0.0, 0.5, 0.0));
    }

    #[test]
    fn colour_is_full_brightness_and_ink_carries_the_darkness() {
        let dark_blue = Rgba([0, 0, 128, 255]);
        let bright_blue = Rgba([0, 0, 255, 255]);
        let glyphs = convert(&two_cells(dark_blue, bright_blue), 1, "░▒▓█");
        assert_eq!(glyphs[0].glyph.character, '░');
        assert_eq!(glyphs[1].glyph.character, '█');
        let blue = Vec4::new(0.0, 0.0, 1.0, 1.0);
        assert!(glyphs.iter().all(|glyph| glyph.glyph.colour == blue));
    }

    #[test]
    fn brighten_zero_keeps_the_cell_colour() {
        let dark_blue = Rgba([0, 0, 128, 255]);
        let options = density_options(1, "░▒▓█", 0.0);
        let art = convert_image(&two_cells(dark_blue, dark_blue), &options).unwrap();
        let colour = art.frames()[0].glyphs[0].glyph.colour;
        let expected = Vec4::new(0.0, 0.0, crate::colour::srgb_to_linear(128), 1.0);
        assert!((colour - expected).length() < 1e-6, "{colour}");
    }

    #[test]
    fn only_bright_cells_glow() {
        let grey = Rgba([128, 128, 128, 255]);
        let mut options = ConvertOptions::for_image(&two_cells(WHITE, grey));
        options.columns = 1;
        let art = convert_image(&two_cells(WHITE, grey), &options).unwrap();
        let glows: Vec<f32> = art.frames()[0]
            .glyphs
            .iter()
            .map(|glyph| glyph.glyph.glow)
            .collect();
        assert_eq!(glows, [DEFAULT_GLOW, 0.0]);
    }

    #[test]
    fn transparent_and_black_cells_get_no_glyph() {
        let black = Rgba([0, 0, 0, 255]);
        assert!(convert(&two_cells(CLEAR, black), 1, "@").is_empty());
    }

    #[test]
    fn alpha_carries_into_the_glyph_colour() {
        let half_white = Rgba([255, 255, 255, 128]);
        let glyphs = convert(&two_cells(half_white, CLEAR), 1, "#");
        assert_eq!(glyphs[0].glyph.character, '#');
        assert_eq!(
            glyphs[0].glyph.colour,
            Vec4::new(1.0, 1.0, 1.0, 128.0 / 255.0)
        );
    }

    #[test]
    fn ids_count_from_one_and_skip_empty_cells() {
        let image =
            RgbaImage::from_fn(18, 10, |x, _| if x < 6 { CLEAR } else { WHITE });
        let glyphs = convert(&image, 3, "#");
        let ids: Vec<u32> = glyphs.iter().map(|glyph| glyph.id).collect();
        assert_eq!(ids, [1, 2]);
    }

    #[test]
    fn the_pivot_is_the_bottom_centre() {
        let image = RgbaImage::from_pixel(18, 10, WHITE);
        let glyphs = convert(&image, 3, "#");
        let xs: Vec<f32> = glyphs.iter().map(|glyph| glyph.glyph.position.x).collect();
        assert_eq!(xs[1], 0.0);
        assert_eq!(xs[0], -xs[2]);
        assert!(glyphs.iter().all(|glyph| glyph.glyph.position.y == 0.5));
    }

    /// One cell, 9 x 20 pixels, white where `is_ink` says so and black elsewhere.
    fn shape_cell(is_ink: impl Fn(u32, u32) -> bool) -> char {
        let image = RgbaImage::from_fn(9, 20, |x, y| {
            if is_ink(x, y) {
                WHITE
            } else {
                Rgba([0, 0, 0, 255])
            }
        });
        let mut options = ConvertOptions::for_image(&image);
        options.columns = 1;
        options.characters = r"|-_/\".to_owned();
        options.matching = Matching::Shape;
        let art = convert_image(&image, &options).unwrap();
        art.frames()[0].glyphs[0].glyph.character
    }

    #[test]
    fn shape_matching_follows_lines() {
        assert_eq!(shape_cell(|x, _| x == 4), '|');
        assert_eq!(shape_cell(|_, y| y == 10), '-');
        // The underscore sits on the baseline, above the descenders.
        assert_eq!(shape_cell(|_, y| (15..=16).contains(&y)), '_');
        assert_eq!(shape_cell(|x, y| x.abs_diff(8 - y * 8 / 19) <= 1), '/');
        assert_eq!(shape_cell(|x, y| x.abs_diff(y * 8 / 19) <= 1), '\\');
    }

    #[test]
    fn detail_glyphs_go_above_the_base_within_the_budget() {
        let image = RgbaImage::from_fn(36, 40, |x, y| {
            if x.abs_diff(y * 36 / 40) <= 1 {
                WHITE
            } else {
                Rgba([0, 0, 0, 255])
            }
        });
        let mut options = ConvertOptions::for_image(&image);
        options.columns = 4;
        let base = convert_image(&image, &options).unwrap().frames()[0]
            .glyphs
            .len();
        options.detail = 3;
        let art = convert_image(&image, &options).unwrap();
        let glyphs = &art.frames()[0].glyphs;
        let detail = &glyphs[base..];
        assert!(
            !detail.is_empty() && detail.len() <= 3,
            "{} detail",
            detail.len()
        );
        assert!(
            detail
                .iter()
                .all(|glyph| glyph.glyph.position.z == DETAIL_LAYER)
        );
        assert!(
            glyphs[..base]
                .iter()
                .all(|glyph| glyph.glyph.position.z == 0.0)
        );
    }

    #[test]
    fn edges_get_vertical_lines_between_base_and_detail() {
        let image = RgbaImage::from_fn(40, 60, |x, _| match x < 25 {
            true => Rgba([0, 0, 0, 255]),
            false => Rgba([255, 255, 255, 255]),
        });
        let mut options = ConvertOptions::for_image(&image);
        options.columns = 4;
        options.edges = 4;
        options.detail = 2;
        let art = convert_image(&image, &options).unwrap();
        let edges: Vec<&Glyph> = art.frames()[0]
            .glyphs
            .iter()
            .map(|glyph| &glyph.glyph)
            .filter(|glyph| glyph.position.z == EDGE_LAYER)
            .collect();
        assert!(
            !edges.is_empty() && edges.len() <= 4,
            "{} edges",
            edges.len()
        );
        let vertical = |glyph: &&Glyph| "|![]()lI1".contains(glyph.character);
        assert!(edges.iter().all(vertical), "{edges:?}");
    }

    #[test]
    fn a_cell_drawn_on_the_canvas_lands_where_its_glyph_is() {
        let image = RgbaImage::from_pixel(37, 53, WHITE);
        let mut options = ConvertOptions::for_image(&image);
        options.columns = 4;
        let grid = CellGrid::new(&image, &options, 0.45);
        let [width, height] = grid.stamp_size();
        for (column, row) in grid.cells() {
            let [left, top] = grid.cell_top_left(column, row);
            let centre_x = left as f32 + width as f32 / 2.0;
            let centre_y = top as f32 + height as f32 / 2.0;
            let drawn = grid.pixel_to_world(centre_x, centre_y, BASE_LAYER);
            let offset = drawn - grid.position(column, row);
            // Within one pixel, in world units.
            assert!(offset.x.abs() <= 0.45 / grid.cell_width, "{offset}");
            assert!(offset.y.abs() <= 1.0 / grid.cell_height, "{offset}");
        }
    }

    #[test]
    fn rejects_characters_the_font_lacks() {
        let options = density_options(1, "a\u{1f600}", 1.0);
        let result = convert_image(&two_cells(WHITE, WHITE), &options);
        assert_eq!(
            result.err(),
            Some(ConvertError::MissingCharacter('\u{1f600}'))
        );
    }
}
