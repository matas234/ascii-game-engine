use fontdue::Font;

use super::FontError;
use super::tile::Tile;
use super::tile_layout::{OVERSAMPLE, TileLayout};

/// How the font is scaled and placed in one cell size. All of it is in whole pixels
/// except the scale, so every glyph sits on one baseline and the same pixel grid.
pub struct FontFit {
    layout: TileLayout,
    texels_per_em: f32,
    baseline_pixel: u32,
    advance_pixels: f32,
    stroke_change_texels: i32,
    threshold: u8,
}

// Metrics come in whole pixels, so they are measured at a size where that is exact
// enough.
const REFERENCE_PIXELS: f32 = 1000.0;

fn reference_metrics(
    font: &Font,
    character: char,
) -> Result<fontdue::Metrics, FontError> {
    if font.lookup_glyph_index(character) == 0 {
        return Err(FontError::MissingCharacter(character));
    }
    Ok(font.metrics(character, REFERENCE_PIXELS))
}

impl FontFit {
    /// Picks the largest whole cap height, in pixels, for which the ascender to
    /// descender height fits the cell height and the advance fits its width.
    pub fn new(font: &Font, layout: TileLayout) -> Result<Self, FontError> {
        let cap = reference_metrics(font, 'H')?.height as f32;
        let descent = -reference_metrics(font, 'p')?.ymin as f32;
        let advance = reference_metrics(font, '0')?.advance_width;
        let [width, height] = layout.cell_pixels().map(|pixels| pixels as f32);
        let by_width = width * cap / advance;
        let by_height = height * cap / (cap + descent);
        let cap_pixels = by_width.min(by_height).floor().max(1.0);
        let pixels_per_em = cap_pixels / cap * REFERENCE_PIXELS;
        let used_height = cap_pixels + descent / REFERENCE_PIXELS * pixels_per_em;
        let top_pixels = ((height - used_height) / 2.0).floor().max(0.0);
        Ok(Self {
            layout,
            texels_per_em: pixels_per_em * OVERSAMPLE as f32,
            baseline_pixel: (top_pixels + cap_pixels) as u32,
            advance_pixels: advance / REFERENCE_PIXELS * pixels_per_em,
            stroke_change_texels: stroke_change_texels(layout),
            threshold: threshold(layout),
        })
    }

    /// Tries a few sideways shifts of under a pixel and keeps the one whose strokes
    /// fall most cleanly on whole pixels.
    pub fn rasterize(&self, font: &Font, character: char) -> Tile {
        let (metrics, coverage) = font.rasterize(character, self.texels_per_em);
        let candidates = (-2..=1).map(|shift| {
            let tile = self.place(&metrics, &coverage, shift);
            (shift, self.sharpen(&tile))
        });
        let (_, best) = candidates
            .min_by_key(|(shift, tile): &(i64, Tile)| (tile.blur(), shift.abs()))
            .unwrap_or_else(|| (0, Tile::blank(self.layout)));
        best
    }

    /// Whole texels in, whole pixels out: binary at 4x, then a stroke width of one
    /// pixel for the small sizes and for the regular one.
    fn sharpen(&self, tile: &Tile) -> Tile {
        let binary = tile.binarized(self.threshold);
        match self.stroke_change_texels {
            change if change < 0 => binary.eroded(change.unsigned_abs()),
            change => binary.dilated(change.unsigned_abs()),
        }
    }

    fn place(&self, metrics: &fontdue::Metrics, coverage: &[u8], shift: i64) -> Tile {
        let mut tile = Tile::blank(self.layout);
        let [margin_x, margin_y] = self.layout.margin_texels().map(i64::from);
        let origin_x = margin_x + self.left_pixel() * i64::from(OVERSAMPLE);
        let baseline = margin_y + i64::from(self.baseline_pixel * OVERSAMPLE);
        let left = origin_x + i64::from(metrics.xmin) + shift;
        let top = baseline - i64::from(metrics.ymin) - metrics.height as i64;
        let width = metrics.width.max(1);
        for (index, value) in coverage.iter().enumerate() {
            let (column, row) = ((index % width) as i64, (index / width) as i64);
            tile.raise(left + column, top + row, *value);
        }
        tile
    }

    fn left_pixel(&self) -> i64 {
        let [width, _] = self.layout.cell_pixels();
        ((width as f32 - self.advance_pixels) / 2.0).round() as i64
    }
}

/// How much each side of a stroke moves so that it is one pixel wide: the font's
/// strokes are about 0.5, 0.9, 1.5 and 2.1 pixels at the four sizes.
fn stroke_change_texels(layout: TileLayout) -> i32 {
    match layout.cell_pixels()[0] {
        ..=4 => 1,
        5..=9 => 0,
        10..=13 => 0,
        _ => 0,
    }
}

/// Thin strokes need a low threshold to keep a whole pixel of width.
fn threshold(layout: TileLayout) -> u8 {
    match layout.cell_pixels()[0] {
        ..=4 => 128,
        5..=9 => 96,
        10..=13 => 90,
        _ => 128,
    }
}
