use std::fmt;
use std::ops::Range;
use std::time::Duration;

use glam::{Vec3, Vec4};
use image::RgbaImage;

use crate::asset::{ArtFrame, ArtGlyph, GlyphArt};
use crate::colour::srgb_to_linear;
use crate::font_atlas::{BUNDLED_FONT, FontAtlas};
use crate::glyph::Glyph;

const PIXELS_PER_DEFAULT_COLUMN: u32 = 8;
const MAX_DEFAULT_COLUMNS: u32 = 120;
const BASE_LAYER: f32 = 0.0;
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
    /// Characters to choose from. Space is always added.
    pub characters: String,
    /// From 0 to 1. At 0 a glyph keeps its cell's dark colour as well as getting
    /// a sparse character, so dark areas are dimmed twice. At 1 the colour is at
    /// full brightness and only the character shows how dark the cell is.
    pub brighten: f32,
    /// Glow strength for the brightest cells. Cells below 60% brightness do not
    /// glow. 0 turns glow off.
    pub glow: f32,
}

impl ConvertOptions {
    /// Printable ASCII, one column per 8 pixels, at most 120 columns.
    pub fn for_image(image: &RgbaImage) -> Self {
        Self {
            columns: (image.width() / PIXELS_PER_DEFAULT_COLUMN)
                .clamp(1, MAX_DEFAULT_COLUMNS),
            characters: (' '..='~').collect(),
            brighten: 0.0,
            glow: DEFAULT_GLOW,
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
/// The glyph's colour is the cell's average colour scaled up to full brightness,
/// and its ink coverage makes up the rest: a cell at 20% gets a character that
/// inks about 20% of its box. Together they draw the cell's colour. The glyph
/// also takes the cell's average alpha.
pub fn convert_image(
    image: &RgbaImage,
    options: &ConvertOptions,
) -> Result<GlyphArt, ConvertError> {
    if image.width() == 0 || image.height() == 0 {
        return Err(ConvertError::EmptyImage);
    }
    let atlas = FontAtlas::build(BUNDLED_FONT);
    let ramp = CharacterRamp::new(&atlas, &options.characters)?;
    let grid = CellGrid::new(image, options, atlas.character_width);
    let glyphs = grid
        .cells()
        .filter_map(|(column, row)| grid.glyph(image, &ramp, column, row))
        .zip(1..)
        .map(|(glyph, id)| ArtGlyph { id, glyph })
        .collect();
    let frame = ArtFrame {
        duration: STILL_FRAME,
        glyphs,
    };
    Ok(GlyphArt::from_frames(vec![frame]).expect("one frame longer than zero"))
}

/// Candidate characters and their ink coverage, scaled so the densest is 1.
struct CharacterRamp {
    entries: Vec<(char, f32)>,
}

impl CharacterRamp {
    fn new(atlas: &FontAtlas, characters: &str) -> Result<Self, ConvertError> {
        let mut entries = Vec::new();
        for character in characters.chars().chain([' ']) {
            let coverage = atlas
                .ink_coverage(character)
                .ok_or(ConvertError::MissingCharacter(character))?;
            entries.push((character, coverage));
        }
        let densest = entries.iter().map(|entry| entry.1).fold(0.0, f32::max);
        if densest > 0.0 {
            entries.iter_mut().for_each(|entry| entry.1 /= densest);
        }
        Ok(Self { entries })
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
        let rows = (ideal_rows.round() as u32).clamp(1, image.height());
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
        ramp: &CharacterRamp,
        column: u32,
        row: u32,
    ) -> Option<Glyph> {
        let pixels_x = pixel_span(column, self.cell_width);
        let pixels_y = pixel_span(row, self.cell_height);
        let sample = CellSample::average(image, pixels_x, pixels_y);
        if sample.alpha < MIN_VISIBLE_ALPHA {
            return None;
        }
        let peak = sample.colour.max_element();
        let character = ramp.closest(peak)?;
        let kept_darkness = peak.powf(1.0 - self.brighten.clamp(0.0, 1.0));
        let colour = (sample.colour / peak * kept_darkness).extend(sample.alpha);
        let mut glyph = Glyph::new(character, self.position(column, row), colour);
        glyph.glow = glow_for(peak, self.glow);
        Some(glyph)
    }

    /// The cell's centre in world units, relative to the bottom-centre pivot. The
    /// image's rows run downwards and world y runs upwards, so this flips y.
    fn position(&self, column: u32, row: u32) -> Vec3 {
        let x =
            (column as f32 + 0.5 - self.columns as f32 / 2.0) * self.character_width;
        let y = (self.rows - row) as f32 - 0.5;
        Vec3::new(x, y, BASE_LAYER)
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

/// A cell's average linear colour, weighted by alpha, and its average alpha.
struct CellSample {
    colour: Vec3,
    alpha: f32,
}

impl CellSample {
    fn average(image: &RgbaImage, xs: Range<u32>, ys: Range<u32>) -> Self {
        let pixel_count = (xs.len() * ys.len()) as f32;
        let (weighted_colour, total_alpha) = ys
            .flat_map(|y| xs.clone().map(move |x| (x, y)))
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

fn linear_rgba([red, green, blue, alpha]: [u8; 4]) -> Vec4 {
    Vec4::new(
        srgb_to_linear(red),
        srgb_to_linear(green),
        srgb_to_linear(blue),
        f32::from(alpha) / 255.0,
    )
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
    use image::Rgba;

    use super::*;

    const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
    const CLEAR: Rgba<u8> = Rgba([0, 0, 0, 0]);

    /// A 6 x 26 image is two rows of one column: the cell is about 0.45 units wide.
    fn two_cells(top: Rgba<u8>, bottom: Rgba<u8>) -> RgbaImage {
        RgbaImage::from_fn(6, 26, |_, y| if y < 13 { top } else { bottom })
    }

    fn convert(image: &RgbaImage, columns: u32, characters: &str) -> Vec<ArtGlyph> {
        let options = ConvertOptions {
            columns,
            characters: characters.to_owned(),
            brighten: 1.0,
            glow: 0.0,
        };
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
        let options = ConvertOptions {
            columns: 1,
            characters: "░▒▓█".to_owned(),
            brighten: 0.0,
            glow: 0.0,
        };
        let art = convert_image(&two_cells(dark_blue, dark_blue), &options).unwrap();
        let colour = art.frames()[0].glyphs[0].glyph.colour;
        let expected = Vec4::new(0.0, 0.0, srgb_to_linear(128), 1.0);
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

    #[test]
    fn rejects_characters_the_font_lacks() {
        let options = ConvertOptions {
            columns: 1,
            characters: "a\u{1f600}".to_owned(),
            brighten: 1.0,
            glow: 0.0,
        };
        let result = convert_image(&two_cells(WHITE, WHITE), &options);
        assert_eq!(
            result.err(),
            Some(ConvertError::MissingCharacter('\u{1f600}'))
        );
    }
}
