use std::ops::Range;

use image::RgbaImage;

use super::linear_rgba;
use crate::font_atlas::FontAtlas;

/// Cells and characters are compared as grids of this many columns and rows,
/// about the shape of the character box.
const GRID: [u32; 2] = [8, 18];
// The usual SSIM constants for values from 0 to 1. They keep scores stable
// where a cell or a character is flat.
const MEAN_STABILITY: f32 = 0.01 * 0.01;
const VARIANCE_STABILITY: f32 = 0.03 * 0.03;

/// Picks the character whose ink pattern looks most like the cell, by SSIM.
pub(super) struct ShapeMatcher {
    shapes: Vec<(char, Vec<f32>)>,
}

impl ShapeMatcher {
    /// Ink is scaled so the densest character averages 1, like a white cell.
    pub(super) fn new(atlas: &FontAtlas, characters: &[char]) -> Self {
        let mut shapes: Vec<(char, Vec<f32>)> = characters
            .iter()
            .map(|&character| {
                let ink = atlas.ink_grid(character, GRID);
                (character, ink.expect("candidates are in the font"))
            })
            .collect();
        let densest = shapes.iter().map(|(_, ink)| mean(ink)).fold(0.0, f32::max);
        if densest > 0.0 {
            for (_, ink) in &mut shapes {
                ink.iter_mut().for_each(|value| *value /= densest);
            }
        }
        for (_, ink) in &mut shapes {
            *ink = blur(ink);
        }
        Self { shapes }
    }

    /// `None` when the best match has no ink.
    pub(super) fn closest(&self, cell: &[f32]) -> Option<char> {
        let score = |shape: &&(char, Vec<f32>)| ssim(cell, &shape.1);
        let (character, ink) = self
            .shapes
            .iter()
            .max_by(|first, second| score(first).total_cmp(&score(second)))?;
        (mean(ink) > 0.0).then_some(*character)
    }
}

/// The cell's brightness as a grid, row by row from the top. Each pixel counts
/// its strongest colour channel times its alpha. Dividing by the cell's alpha
/// leaves an evenly translucent cell the same shape as an opaque one, since the
/// glyph's own alpha already shows the translucency.
pub(super) fn brightness_grid(
    image: &RgbaImage,
    xs: &Range<u32>,
    ys: &Range<u32>,
    cell_alpha: f32,
) -> Vec<f32> {
    let [columns, rows] = GRID;
    let mut grid = Vec::with_capacity((columns * rows) as usize);
    for row in 0..rows {
        for column in 0..columns {
            let part_xs = part_span(xs, column, columns);
            let part_ys = part_span(ys, row, rows);
            grid.push(mean_brightness(image, part_xs, part_ys) / cell_alpha);
        }
    }
    blur(&grid)
}

/// Part `index` of `parts` equal parts of `span`. Never empty, so a cell smaller
/// than the grid repeats its pixels.
fn part_span(span: &Range<u32>, index: u32, parts: u32) -> Range<u32> {
    let length = span.len() as u32;
    let start = span.start + index * length / parts;
    let end = span.start + (index + 1) * length / parts;
    start..end.max(start + 1)
}

fn mean_brightness(image: &RgbaImage, xs: Range<u32>, ys: Range<u32>) -> f32 {
    let pixel_count = (xs.len() * ys.len()) as f32;
    let total: f32 = ys
        .flat_map(|y| xs.clone().map(move |x| (x, y)))
        .map(|(x, y)| linear_rgba(image.get_pixel(x, y).0))
        .map(|pixel| pixel.truncate().max_element() * pixel.w)
        .sum();
    total / pixel_count
}

/// Structural similarity: 1 for identical grids, lower as their brightness or
/// pattern differ. It leaves out SSIM's contrast term, because ink is scaled up
/// to match a white cell, which gives thin characters far more contrast than
/// any cell and would rule them out.
fn ssim(first: &[f32], second: &[f32]) -> f32 {
    let (first_mean, second_mean) = (mean(first), mean(second));
    let count = first.len() as f32;
    let (mut first_variance, mut second_variance, mut covariance) = (0.0, 0.0, 0.0);
    for (a, b) in first.iter().zip(second) {
        let (a, b) = (a - first_mean, b - second_mean);
        first_variance += a * a / count;
        second_variance += b * b / count;
        covariance += a * b / count;
    }
    let means = (2.0 * first_mean * second_mean + MEAN_STABILITY)
        / (first_mean * first_mean + second_mean * second_mean + MEAN_STABILITY);
    let pattern_stability = VARIANCE_STABILITY / 2.0;
    let patterns = (covariance + pattern_stability)
        / ((first_variance * second_variance).sqrt() + pattern_stability);
    means * patterns
}

/// Softens a grid with a 1-2-1 kernel across and down. A line that misses a
/// character's ink by a part or two then still overlaps it, which SSIM needs.
fn blur(grid: &[f32]) -> Vec<f32> {
    let [columns, rows] = GRID.map(|size| size as usize);
    let across = blur_pass(grid, |index, step| {
        let column = (index % columns) as isize + step;
        (0..columns as isize)
            .contains(&column)
            .then(|| index as isize + step)
    });
    blur_pass(&across, |index, step| {
        let row = (index / columns) as isize + step;
        (0..rows as isize)
            .contains(&row)
            .then(|| index as isize + step * columns as isize)
    })
}

/// One pass of the 1-2-1 kernel. `neighbour` gives the index one step away, or
/// `None` past the edge, where the value itself is used instead.
fn blur_pass(
    grid: &[f32],
    neighbour: impl Fn(usize, isize) -> Option<isize>,
) -> Vec<f32> {
    let value_at = |index: usize, step: isize| {
        neighbour(index, step).map_or(grid[index], |other| grid[other as usize])
    };
    (0..grid.len())
        .map(|index| {
            (value_at(index, -1) + 2.0 * grid[index] + value_at(index, 1)) / 4.0
        })
        .collect()
}

fn mean(values: &[f32]) -> f32 {
    values.iter().sum::<f32>() / values.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_grids_score_one_and_opposites_score_lower() {
        let stripes: Vec<f32> = (0..8).map(|index| (index % 2) as f32).collect();
        let inverted: Vec<f32> = stripes.iter().map(|value| 1.0 - value).collect();
        assert!((ssim(&stripes, &stripes) - 1.0).abs() < 1e-6);
        assert!(ssim(&stripes, &inverted) < 0.0);
    }

    #[test]
    fn blur_spreads_a_point_and_keeps_the_total() {
        let mut grid = vec![0.0; 8 * 18];
        grid[8 * 9 + 4] = 16.0;
        let blurred = blur(&grid);
        assert_eq!(blurred[8 * 9 + 4], 4.0);
        assert_eq!(blurred[8 * 9 + 5], 2.0);
        assert_eq!(blurred[8 * 10 + 5], 1.0);
        assert_eq!(blurred.iter().sum::<f32>(), 16.0);
    }

    #[test]
    fn parts_cover_the_span_and_are_never_empty() {
        assert_eq!(part_span(&(10..18), 0, 4), 10..12);
        assert_eq!(part_span(&(10..18), 3, 4), 16..18);
        assert_eq!(part_span(&(0..2), 1, 4), 0..1);
    }
}
