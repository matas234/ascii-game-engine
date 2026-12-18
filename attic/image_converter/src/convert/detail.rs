use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::ops::Range;

use glam::{Vec3, Vec4};
use image::RgbaImage;

use super::{BaseGlyph, CellGrid, DETAIL_LAYER, kept_darkness, points};
use crate::colour::linear_rgba;
use crate::font_atlas::FontAtlas;
use crate::glyph::Glyph;

// A detail glyph must cut the squared error by this much per pixel of its box,
// or it is not worth adding.
const MIN_GAIN_PER_PIXEL: f32 = 0.0005;
// Offsets in pixels tried around each spot, across and down.
const NUDGES: [i32; 3] = [-2, 0, 2];
// Error is measured on square blocks about a sixth of a cell tall: roughly a
// stroke and the gap beside it. The gaps between a glyph's strokes then do not
// count as error, so glyphs are not stacked to fill them.
const BLOCKS_PER_CELL_HEIGHT: u32 = 6;

/// A canvas with the base layer drawn on it.
pub(super) fn base_canvas(
    image: &RgbaImage,
    grid: &CellGrid,
    stamps: &Stamps,
    base: &[BaseGlyph],
) -> Canvas {
    let mut canvas = Canvas::new(image, grid.brighten, stamps.densest, stamps.block());
    for glyph in base {
        let [left, top] = grid.cell_top_left(glyph.column, glyph.row);
        let rect = Rect::new(left, top, stamps.size);
        canvas.stamp(stamps.ink(glyph.glyph.character), rect, glyph.glyph.colour);
    }
    canvas
}

/// Adds up to `budget` glyphs off the grid, each where the drawn result differs
/// most from the image. They are listed in the order they were placed, so each
/// draws over the ones it was fitted on top of.
pub(super) fn add_detail(
    canvas: &mut Canvas,
    grid: &CellGrid,
    stamps: &Stamps,
    budget: u32,
) -> Vec<Glyph> {
    if budget == 0 {
        return Vec::new();
    }
    let mut search = Search::new(canvas, stamps.size);
    let mut detail = Vec::new();
    while detail.len() < budget as usize {
        let Some(placement) = search.next_placement(canvas, stamps) else {
            break;
        };
        placement.draw(canvas, stamps);
        search.refresh(canvas, placement.rect);
        detail.push(placement.glyph(grid, DETAIL_LAYER));
    }
    detail
}

/// Each candidate character's ink, sampled at the size of a cell in pixels.
pub(super) struct Stamps {
    pub(super) size: [u32; 2],
    densest: f32,
    inks: Vec<(char, Vec<f32>)>,
}

impl Stamps {
    pub(super) fn new(atlas: &FontAtlas, characters: &[char], size: [u32; 2]) -> Self {
        let inks: Vec<(char, Vec<f32>)> = characters
            .iter()
            .map(|&character| {
                let ink = atlas.ink_grid(character, size);
                (character, ink.expect("candidates are in the font"))
            })
            .collect();
        let densest = characters
            .iter()
            .filter_map(|&character| atlas.ink_coverage(character))
            .fold(0.0, f32::max);
        Self {
            size,
            densest,
            inks,
        }
    }

    /// The least a glyph must cut the error by to be worth adding.
    pub(super) fn min_gain(&self) -> f32 {
        let [width, height] = self.size;
        MIN_GAIN_PER_PIXEL * (width * height) as f32
    }

    fn block(&self) -> u32 {
        (self.size[1] as f32 / BLOCKS_PER_CELL_HEIGHT as f32)
            .round()
            .max(1.0) as u32
    }

    pub(super) fn ink(&self, character: char) -> &[f32] {
        let (_, ink) = self
            .inks
            .iter()
            .find(|(candidate, _)| *candidate == character)
            .expect("base glyphs use candidate characters");
        ink
    }

    /// Characters with ink. Space cannot add detail.
    pub(super) fn inked(&self) -> impl Iterator<Item = &(char, Vec<f32>)> {
        self.inks
            .iter()
            .filter(|(_, ink)| ink.iter().any(|&value| value > 0.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rect {
    left: i32,
    top: i32,
    width: u32,
    height: u32,
}

impl Rect {
    pub(super) fn new(left: i32, top: i32, [width, height]: [u32; 2]) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    fn centre(&self) -> [f32; 2] {
        [
            self.left as f32 + self.width as f32 / 2.0,
            self.top as f32 + self.height as f32 / 2.0,
        ]
    }

    fn right(&self) -> i32 {
        self.left + self.width as i32
    }

    fn bottom(&self) -> i32 {
        self.top + self.height as i32
    }
}

/// What the glyphs placed so far draw, in linear colour over black, and the
/// image as the chosen style would draw it. Error compares block sums.
pub(super) struct Canvas {
    width: u32,
    height: u32,
    block: u32,
    blocks_across: u32,
    drawn: Vec<Vec3>,
    block_target: Vec<Vec3>,
    block_drawn: Vec<Vec3>,
    block_pixels: Vec<f32>,
}

/// What a glyph's ink would change in one block: the sum of what it covers and
/// the sum of its ink.
#[derive(Clone, Copy, Default)]
struct BlockCover {
    covered: Vec3,
    ink: f32,
}

impl Canvas {
    /// The base layer darkens a pixel the way it darkens a cell, and its
    /// densest character inks only part of its box. The target does both, so
    /// only missing detail counts as error.
    pub(super) fn new(
        image: &RgbaImage,
        brighten: f32,
        densest: f32,
        block: u32,
    ) -> Self {
        let blocks_across = image.width().div_ceil(block);
        let block_count = (blocks_across * image.height().div_ceil(block)) as usize;
        let mut canvas = Self {
            width: image.width(),
            height: image.height(),
            block,
            blocks_across,
            drawn: vec![Vec3::ZERO; (image.width() * image.height()) as usize],
            block_target: vec![Vec3::ZERO; block_count],
            block_drawn: vec![Vec3::ZERO; block_count],
            block_pixels: vec![0.0; block_count],
        };
        for (x, y, pixel) in image.enumerate_pixels() {
            let block = canvas.block_of(x, y);
            let target = styled(linear_rgba(pixel.0), brighten) * densest;
            canvas.block_target[block] += target;
            canvas.block_pixels[block] += 1.0;
        }
        canvas
    }

    /// What has been drawn, row by row, in linear colour over black.
    pub(super) fn drawn(&self) -> &[Vec3] {
        &self.drawn
    }

    fn block_of(&self, x: u32, y: u32) -> usize {
        ((y / self.block) * self.blocks_across + x / self.block) as usize
    }

    /// Triples of (index into a stamp's ink, x, y) for the part of `rect` inside
    /// the canvas.
    fn footprint(&self, rect: Rect) -> impl Iterator<Item = (usize, u32, u32)> + use<> {
        let (width, height) = (self.width as i32, self.height as i32);
        (0..rect.height as i32).flat_map(move |row| {
            (0..rect.width as i32).filter_map(move |column| {
                let (x, y) = (rect.left + column, rect.top + row);
                let inside = (0..width).contains(&x) && (0..height).contains(&y);
                let ink_index = (row * rect.width as i32 + column) as usize;
                inside.then_some((ink_index, x as u32, y as u32))
            })
        })
    }

    /// Draws ink over what is there, the way the renderer blends a glyph.
    pub(super) fn stamp(&mut self, ink: &[f32], rect: Rect, colour: Vec4) {
        for (ink_index, x, y) in self.footprint(rect) {
            let pixel = (y * self.width + x) as usize;
            let coverage = ink[ink_index] * colour.w;
            let before = self.drawn[pixel];
            let after = before * (1.0 - coverage) + colour.truncate() * coverage;
            self.drawn[pixel] = after;
            let block = self.block_of(x, y);
            self.block_drawn[block] += after - before;
        }
    }

    /// Block columns and rows that `rect` touches.
    fn blocks_under(&self, rect: Rect) -> (Range<u32>, Range<u32>) {
        let clamp = |value: i32, limit: u32| value.clamp(0, limit as i32) as u32;
        let first_x = clamp(rect.left, self.width) / self.block;
        let first_y = clamp(rect.top, self.height) / self.block;
        let end_x = clamp(rect.right(), self.width).div_ceil(self.block);
        let end_y = clamp(rect.bottom(), self.height).div_ceil(self.block);
        (first_x..end_x, first_y..end_y)
    }

    fn block_error(&self, block: usize) -> f32 {
        let difference = self.block_target[block] - self.block_drawn[block];
        difference.length_squared() / self.block_pixels[block]
    }

    fn error(&self, rect: Rect) -> f32 {
        let (columns, rows) = self.blocks_under(rect);
        points(columns, rows)
            .map(|(column, row)| {
                self.block_error((row * self.blocks_across + column) as usize)
            })
            .sum()
    }

    /// For each block under `rect`, in row order: its index and what `ink`
    /// would cover there.
    fn cover(&self, ink: &[f32], rect: Rect) -> Vec<(usize, BlockCover)> {
        let (columns, rows) = self.blocks_under(rect);
        let mut covers: Vec<(usize, BlockCover)> =
            points(columns.clone(), rows.clone())
                .map(|(column, row)| {
                    (
                        (row * self.blocks_across + column) as usize,
                        BlockCover::default(),
                    )
                })
                .collect();
        let local = |x: u32, y: u32| {
            let column = x / self.block - columns.start;
            let row = y / self.block - rows.start;
            (row * columns.len() as u32 + column) as usize
        };
        for (ink_index, x, y) in self.footprint(rect) {
            let coverage = ink[ink_index];
            let cover = &mut covers[local(x, y)].1;
            cover.covered += self.drawn[(y * self.width + x) as usize] * coverage;
            cover.ink += coverage;
        }
        covers
    }

    /// The best colour for `ink` at `rect`, and how much it would cut the error.
    /// The colour is never darker than what the ink covers, so detail glyphs
    /// only add light: over a game scene a darkening glyph shows as black ink.
    pub(super) fn fit(&self, ink: &[f32], rect: Rect) -> (Vec3, f32) {
        let covers = self.cover(ink, rect);
        let residual = |block: usize, cover: &BlockCover| {
            self.block_target[block] - self.block_drawn[block] + cover.covered
        };
        let (mut weighted, mut ink_squared) = (Vec3::ZERO, 0.0);
        let (mut covered, mut total_ink) = (Vec3::ZERO, 0.0);
        for (block, cover) in &covers {
            let pixels = self.block_pixels[*block];
            weighted += residual(*block, cover) * cover.ink / pixels;
            ink_squared += cover.ink * cover.ink / pixels;
            covered += cover.covered;
            total_ink += cover.ink;
        }
        if total_ink == 0.0 {
            return (Vec3::ZERO, 0.0);
        }
        let under = covered / total_ink;
        let colour = (weighted / ink_squared).max(under).min(Vec3::ONE);
        let gain = covers
            .iter()
            .map(|(block, cover)| {
                let after = residual(*block, cover) - colour * cover.ink;
                self.block_error(*block)
                    - after.length_squared() / self.block_pixels[*block]
            })
            .sum();
        (colour, gain)
    }
}

/// A pixel's colour as the base layer would draw it: dimmed by its own
/// brightness, as much as `brighten` leaves, and by its alpha.
pub(super) fn styled(pixel: Vec4, brighten: f32) -> Vec3 {
    let colour = pixel.truncate();
    colour * kept_darkness(colour.max_element(), brighten) * pixel.w
}

/// A character, where its box goes on the canvas, and its colour.
pub(super) struct Placement {
    pub(super) character: char,
    pub(super) rect: Rect,
    pub(super) colour: Vec3,
}

impl Placement {
    pub(super) fn draw(&self, canvas: &mut Canvas, stamps: &Stamps) {
        let ink = stamps.ink(self.character);
        canvas.stamp(ink, self.rect, self.colour.extend(1.0));
    }

    pub(super) fn glyph(&self, grid: &CellGrid, layer: f32) -> Glyph {
        let [x, y] = self.rect.centre();
        let position = grid.pixel_to_world(x, y, layer);
        Glyph::new(self.character, position, self.colour.extend(1.0))
    }
}

/// Spots to try, each half a cell, worst first.
struct Search {
    tile_size: [u32; 2],
    tiles_across: u32,
    tiles_down: u32,
    queue: BinaryHeap<Tile>,
    exhausted: Vec<bool>,
}

#[derive(PartialEq)]
struct Tile {
    error: f32,
    index: usize,
}

impl Eq for Tile {}

impl Ord for Tile {
    fn cmp(&self, other: &Self) -> Ordering {
        self.error.total_cmp(&other.error)
    }
}

impl PartialOrd for Tile {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Search {
    fn new(canvas: &Canvas, [cell_width, cell_height]: [u32; 2]) -> Self {
        let tile_size = [(cell_width / 2).max(1), (cell_height / 2).max(1)];
        let tiles_across = canvas.width.div_ceil(tile_size[0]);
        let tiles_down = canvas.height.div_ceil(tile_size[1]);
        let mut search = Self {
            tile_size,
            tiles_across,
            tiles_down,
            queue: BinaryHeap::new(),
            exhausted: vec![false; (tiles_across * tiles_down) as usize],
        };
        for index in 0..search.exhausted.len() {
            search.push(canvas, index);
        }
        search
    }

    fn tile_rect(&self, index: usize) -> Rect {
        let column = index as u32 % self.tiles_across;
        let row = index as u32 / self.tiles_across;
        let [width, height] = self.tile_size;
        Rect::new(
            (column * width) as i32,
            (row * height) as i32,
            self.tile_size,
        )
    }

    fn push(&mut self, canvas: &Canvas, index: usize) {
        let error = canvas.error(self.tile_rect(index));
        self.queue.push(Tile { error, index });
    }

    /// The best glyph for the worst tile that a glyph still helps. Entries
    /// whose error changed since they were queued go back with the new value.
    fn next_placement(
        &mut self,
        canvas: &Canvas,
        stamps: &Stamps,
    ) -> Option<Placement> {
        while let Some(tile) = self.queue.pop() {
            if self.exhausted[tile.index] {
                continue;
            }
            let error = canvas.error(self.tile_rect(tile.index));
            if (error - tile.error).abs() > f32::EPSILON * tile.error.max(1.0) {
                self.queue.push(Tile { error, ..tile });
                continue;
            }
            let spot = centred_rect(self.tile_rect(tile.index), stamps.size);
            if let Some(placement) = best_placement(canvas, stamps, spot) {
                return Some(placement);
            }
            self.exhausted[tile.index] = true;
        }
        None
    }

    /// Queues the current error of every tile under `rect`.
    fn refresh(&mut self, canvas: &Canvas, rect: Rect) {
        let [width, height] = self.tile_size.map(|size| size as i32);
        let first_column = (rect.left / width).max(0);
        let first_row = (rect.top / height).max(0);
        let last_column = (rect.right() / width).min(self.tiles_across as i32 - 1);
        let last_row = (rect.bottom() / height).min(self.tiles_down as i32 - 1);
        for row in first_row..=last_row {
            for column in first_column..=last_column {
                self.push(canvas, (row * self.tiles_across as i32 + column) as usize);
            }
        }
    }
}

/// A glyph-sized rect centred on `tile`.
fn centred_rect(tile: Rect, [width, height]: [u32; 2]) -> Rect {
    let [centre_x, centre_y] = tile.centre();
    let left = (centre_x - width as f32 / 2.0).round() as i32;
    let top = (centre_y - height as f32 / 2.0).round() as i32;
    Rect::new(left, top, [width, height])
}

/// Tries every inked character at `spot`, nudged a little each way.
fn best_placement(canvas: &Canvas, stamps: &Stamps, spot: Rect) -> Option<Placement> {
    let Rect { left, top, .. } = spot;
    let min_gain = stamps.min_gain();
    // A glyph can at most remove all the error under it.
    let reach = NUDGES[NUDGES.len() - 1];
    let reach_size = stamps.size.map(|size| size + 2 * reach as u32);
    if canvas.error(Rect::new(left - reach, top - reach, reach_size)) <= min_gain {
        return None;
    }
    let nudges: Vec<(i32, i32)> = NUDGES
        .iter()
        .flat_map(|&x| NUDGES.map(|y| (x, y)))
        .collect();
    stamps
        .inked()
        .flat_map(|(character, ink)| {
            nudges.iter().map(move |&(nudge_x, nudge_y)| {
                let rect = Rect::new(left + nudge_x, top + nudge_y, stamps.size);
                let (colour, gain) = canvas.fit(ink, rect);
                let character = *character;
                (
                    gain,
                    Placement {
                        character,
                        rect,
                        colour,
                    },
                )
            })
        })
        .filter(|(gain, _)| *gain > min_gain)
        // Keeps the first of equal gains, so results do not depend on ties.
        .reduce(|best, next| if next.0 > best.0 { next } else { best })
        .map(|(_, placement)| placement)
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    fn canvas_of(width: u32, height: u32, colour: [u8; 4], block: u32) -> Canvas {
        let image = RgbaImage::from_pixel(width, height, Rgba(colour));
        Canvas::new(&image, 1.0, 1.0, block)
    }

    #[test]
    fn stamping_full_ink_paints_the_colour() {
        let mut canvas = canvas_of(4, 4, [0, 0, 0, 255], 1);
        let rect = Rect::new(1, 1, [2, 2]);
        canvas.stamp(&[1.0; 4], rect, Vec4::new(0.0, 1.0, 0.0, 1.0));
        assert_eq!(canvas.drawn[5], Vec3::Y);
        assert_eq!(canvas.drawn[0], Vec3::ZERO);
        assert_eq!(canvas.block_drawn[5], Vec3::Y);
    }

    #[test]
    fn fit_finds_the_colour_that_removes_the_error() {
        let canvas = canvas_of(4, 4, [255, 0, 0, 255], 1);
        let (colour, gain) = canvas.fit(&[1.0; 4], Rect::new(0, 0, [2, 2]));
        assert!((colour - Vec3::X).length() < 1e-5);
        assert!((gain - 4.0).abs() < 1e-4);
    }

    #[test]
    fn gaps_between_strokes_do_not_count_as_error() {
        let mut canvas = canvas_of(2, 2, [255, 255, 255, 255], 2);
        let checkerboard = [1.0, 0.0, 0.0, 1.0];
        canvas.stamp(
            &checkerboard,
            Rect::new(0, 0, [2, 2]),
            Vec4::new(2.0, 2.0, 2.0, 1.0),
        );
        assert!(canvas.error(Rect::new(0, 0, [2, 2])) < 1e-6);
    }

    #[test]
    fn detail_glyphs_never_darken() {
        let mut canvas = canvas_of(2, 2, [0, 0, 0, 255], 1);
        canvas.stamp(&[1.0; 4], Rect::new(0, 0, [2, 2]), Vec4::ONE);
        let (colour, gain) = canvas.fit(&[1.0; 4], Rect::new(0, 0, [2, 2]));
        assert_eq!(colour, Vec3::ONE);
        assert!(gain <= 0.0);
    }

    #[test]
    fn stamps_off_the_edge_are_clipped() {
        let mut canvas = canvas_of(2, 2, [0, 0, 0, 255], 1);
        canvas.stamp(&[1.0; 9], Rect::new(-1, -1, [3, 3]), Vec4::ONE);
        assert!(canvas.drawn.iter().all(|&pixel| pixel == Vec3::ONE));
    }

    #[test]
    fn styled_target_matches_the_base_layer_dimming() {
        let half_grey = Vec4::new(0.5, 0.5, 0.5, 1.0);
        assert_eq!(styled(half_grey, 0.0), Vec3::splat(0.25));
        assert_eq!(styled(half_grey, 1.0), Vec3::splat(0.5));
    }
}
