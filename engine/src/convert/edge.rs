use std::f32::consts::{FRAC_PI_2, PI};

use glam::Vec3;
use image::RgbaImage;

use super::detail::{Canvas, MIN_GAIN_PER_PIXEL, Placement, Rect, Stamps, styled};
use super::{CellGrid, EDGE_LAYER, linear_rgba};
use crate::font_atlas::FontAtlas;
use crate::glyph::Glyph;

// A character counts as a line when its ink is at least this many times longer
// than it is wide.
const MIN_ELONGATION: f32 = 3.0;
// A line character's middle third may sit this far off the line through its end
// thirds, as a fraction of its length. Braces and parentheses bend more than
// 0.07, straight strokes and brackets less than 0.04.
const MAX_BEND: f32 = 0.05;
// Columns and rows used to measure a stroke: the shape of the character box.
const MEASURE_GRID: [u32; 2] = [45, 100];
// How far a line character's direction may be from an edge's, in radians.
const ANGLE_TOLERANCE: f32 = 25.0 * PI / 180.0;
// Characters this much further from the edge's direction than the closest
// character are not tried, so a vertical edge gets `|`, not `\`.
const ANGLE_MARGIN: f32 = 10.0 * PI / 180.0;
// Weaker edges are not tried. 1 is a step from black to white.
const MIN_EDGE_STRENGTH: f32 = 0.05;

/// Adds up to `budget` line characters along the image's edges, strongest edge
/// first. Each must improve the canvas, so edges the base layer already draws
/// get nothing.
pub(super) fn add_edges(
    image: &RgbaImage,
    canvas: &mut Canvas,
    grid: &CellGrid,
    stamps: &Stamps,
    atlas: &FontAtlas,
    budget: u32,
) -> Vec<Glyph> {
    if budget == 0 {
        return Vec::new();
    }
    let lines = measure_lines(atlas, stamps);
    let mut claimed = Claimed::new(image.width(), image.height(), stamps.size);
    let mut glyphs = Vec::new();
    for edge in find_edges(image, grid.brighten) {
        if glyphs.len() >= budget as usize {
            break;
        }
        if claimed.contains(&edge) {
            continue;
        }
        let Some((line, placement)) = best_line(canvas, stamps, &lines, &edge) else {
            continue;
        };
        placement.draw(canvas, stamps);
        claimed.claim(line, &edge);
        glyphs.push(placement.glyph(grid, EDGE_LAYER));
    }
    glyphs
}

/// A character whose ink is one straight stroke.
#[derive(Debug)]
struct Line {
    character: char,
    /// Radians from the x axis, with y pointing down.
    angle: f32,
    /// The stroke's centre, as a fraction of the character box.
    centre: [f32; 2],
    /// The stroke's length, in character-box heights.
    length: f32,
}

impl Line {
    /// The box that puts the stroke's centre on `edge`.
    fn rect_on(&self, edge: &Edge, [width, height]: [u32; 2]) -> Rect {
        let left = edge.x as f32 + 0.5 - self.centre[0] * width as f32;
        let top = edge.y as f32 + 0.5 - self.centre[1] * height as f32;
        Rect::new(left.round() as i32, top.round() as i32, [width, height])
    }
}

fn measure_lines(atlas: &FontAtlas, stamps: &Stamps) -> Vec<Line> {
    stamps
        .inked()
        .filter_map(|(character, _)| measure_line(atlas, *character))
        .collect()
}

fn measure_line(atlas: &FontAtlas, character: char) -> Option<Line> {
    let [columns, rows] = MEASURE_GRID;
    let ink = atlas.ink_grid(character, MEASURE_GRID)?;
    let spread = Spread::of(&ink, columns as usize)?;
    let (major, minor) = spread.axes();
    if major < MIN_ELONGATION * MIN_ELONGATION * minor {
        return None;
    }
    if spread.bend(&ink, columns as usize) > MAX_BEND {
        return None;
    }
    Some(Line {
        character,
        angle: spread.angle(),
        centre: [
            spread.centre[0] / columns as f32,
            spread.centre[1] / rows as f32,
        ],
        // A straight stroke of length L spreads its ink with variance L² / 12.
        length: (12.0 * major).sqrt() / rows as f32,
    })
}

/// Where ink lies: its centre and how it spreads around it.
struct Spread {
    centre: [f32; 2],
    xx: f32,
    yy: f32,
    xy: f32,
}

impl Spread {
    fn of(ink: &[f32], columns: usize) -> Option<Self> {
        let at = |index: usize| ((index % columns) as f32, (index / columns) as f32);
        let total: f32 = ink.iter().sum();
        if total == 0.0 {
            return None;
        }
        let (mut sum_x, mut sum_y) = (0.0, 0.0);
        for (index, &value) in ink.iter().enumerate() {
            let (x, y) = at(index);
            sum_x += value * x;
            sum_y += value * y;
        }
        let centre = [sum_x / total, sum_y / total];
        let mut spread = Self {
            centre,
            xx: 0.0,
            yy: 0.0,
            xy: 0.0,
        };
        for (index, &value) in ink.iter().enumerate() {
            let (x, y) = at(index);
            let (dx, dy) = (x - centre[0], y - centre[1]);
            spread.xx += value * dx * dx / total;
            spread.yy += value * dy * dy / total;
            spread.xy += value * dx * dy / total;
        }
        Some(spread)
    }

    /// The variance along the stroke and across it.
    fn axes(&self) -> (f32, f32) {
        principal_axes(self.xx, self.yy, self.xy)
    }

    fn angle(&self) -> f32 {
        0.5 * (2.0 * self.xy).atan2(self.xx - self.yy)
    }

    /// How far the middle third of the ink, along the stroke, sits from the
    /// line through the other two thirds, as a fraction of the stroke's length.
    fn bend(&self, ink: &[f32], columns: usize) -> f32 {
        let length = (12.0 * self.axes().0).sqrt();
        let angle = self.angle();
        let (along_x, along_y) = (angle.cos(), angle.sin());
        let mut thirds = [(0.0f32, 0.0f32); 3];
        for (index, &value) in ink.iter().enumerate() {
            let x = (index % columns) as f32 - self.centre[0];
            let y = (index / columns) as f32 - self.centre[1];
            let along = (x * along_x + y * along_y) / length + 0.5;
            let third = (along * 3.0).clamp(0.0, 2.0) as usize;
            thirds[third].0 += value * (x * along_y - y * along_x);
            thirds[third].1 += value;
        }
        let offset = |(across, total): (f32, f32)| across / total.max(f32::EPSILON);
        let ends = (offset(thirds[0]) + offset(thirds[2])) / 2.0;
        (offset(thirds[1]) - ends).abs() / length
    }
}

/// The larger and smaller eigenvalues of a symmetric 2 x 2 matrix.
fn principal_axes(xx: f32, yy: f32, xy: f32) -> (f32, f32) {
    let mean = (xx + yy) / 2.0;
    let offset = (((xx - yy) / 2.0).powi(2) + xy * xy).sqrt();
    (mean + offset, (mean - offset).max(0.0))
}

/// The difference between two directions, ignoring which way along them.
fn angle_between(first: f32, second: f32) -> f32 {
    let difference = (first - second).rem_euclid(PI);
    difference.min(PI - difference)
}

/// A pixel on an edge, as thin as one pixel.
#[derive(Debug)]
struct Edge {
    x: u32,
    y: u32,
    strength: f32,
    /// The edge's direction in radians, with y pointing down.
    angle: f32,
}

/// Edges of the image as the base layer styles it, strongest first. Colour
/// channels count together, so two colours of equal brightness still meet at
/// an edge.
fn find_edges(image: &RgbaImage, brighten: f32) -> Vec<Edge> {
    let pixels: Vec<Vec3> = image
        .pixels()
        .map(|pixel| styled(linear_rgba(pixel.0), brighten))
        .collect();
    let field = GradientField::new(&pixels, image.width(), image.height());
    let mut edges: Vec<Edge> = (0..pixels.len())
        .filter_map(|index| field.edge_at(index))
        .collect();
    edges.sort_by(|first, second| second.strength.total_cmp(&first.strength));
    edges
}

/// How strongly, and across which direction, the colour changes at each pixel.
struct GradientField {
    width: u32,
    height: u32,
    strengths: Vec<f32>,
    normals: Vec<f32>,
}

impl GradientField {
    fn new(pixels: &[Vec3], width: u32, height: u32) -> Self {
        let mut field = Self {
            width,
            height,
            strengths: Vec::with_capacity(pixels.len()),
            normals: Vec::with_capacity(pixels.len()),
        };
        for index in 0..pixels.len() {
            let [x, y] = field.coordinates(index).map(|value| value as i32);
            let at = |dx: i32, dy: i32| {
                let column = (x + dx).clamp(0, width as i32 - 1);
                let row = (y + dy).clamp(0, height as i32 - 1);
                pixels[(row * width as i32 + column) as usize]
            };
            let across = (at(1, -1) + at(1, 0) * 2.0 + at(1, 1))
                - (at(-1, -1) + at(-1, 0) * 2.0 + at(-1, 1));
            let down = (at(-1, 1) + at(0, 1) * 2.0 + at(1, 1))
                - (at(-1, -1) + at(0, -1) * 2.0 + at(1, -1));
            // Sobel sums four pixels' worth on each side.
            let (across, down) = (across / 4.0, down / 4.0);
            let (xx, yy, xy) = (across.dot(across), down.dot(down), across.dot(down));
            field.strengths.push(principal_axes(xx, yy, xy).0.sqrt());
            field.normals.push(0.5 * (2.0 * xy).atan2(xx - yy));
        }
        field
    }

    fn coordinates(&self, index: usize) -> [u32; 2] {
        [index as u32 % self.width, index as u32 / self.width]
    }

    fn strength(&self, x: i32, y: i32) -> f32 {
        let inside =
            (0..self.width as i32).contains(&x) && (0..self.height as i32).contains(&y);
        match inside {
            true => self.strengths[(y * self.width as i32 + x) as usize],
            false => 0.0,
        }
    }

    /// An edge if the pixel is strong enough and stronger than its neighbours
    /// across the edge, which thins edges to one pixel.
    fn edge_at(&self, index: usize) -> Option<Edge> {
        let strength = self.strengths[index];
        if strength < MIN_EDGE_STRENGTH {
            return None;
        }
        let normal = self.normals[index];
        let [x, y] = self.coordinates(index);
        let (step_x, step_y) =
            (normal.cos().round() as i32, normal.sin().round() as i32);
        let (x_signed, y_signed) = (x as i32, y as i32);
        let ahead = self.strength(x_signed + step_x, y_signed + step_y);
        let behind = self.strength(x_signed - step_x, y_signed - step_y);
        if strength < ahead || strength <= behind {
            return None;
        }
        Some(Edge {
            x,
            y,
            strength,
            angle: normal + FRAC_PI_2,
        })
    }
}

/// The best line character on `edge` that improves the canvas enough.
fn best_line<'a>(
    canvas: &Canvas,
    stamps: &Stamps,
    lines: &'a [Line],
    edge: &Edge,
) -> Option<(&'a Line, Placement)> {
    let [width, height] = stamps.size;
    let min_gain = MIN_GAIN_PER_PIXEL * (width * height) as f32;
    let off_angle = |line: &Line| angle_between(line.angle, edge.angle);
    let closest = lines.iter().map(off_angle).fold(f32::INFINITY, f32::min);
    let limit = ANGLE_TOLERANCE.min(closest + ANGLE_MARGIN);
    lines
        .iter()
        .filter(|line| off_angle(line) <= limit)
        .map(|line| {
            let rect = line.rect_on(edge, stamps.size);
            let (colour, gain) = canvas.fit(stamps.ink(line.character), rect);
            let character = line.character;
            (
                gain,
                line,
                Placement {
                    character,
                    rect,
                    colour,
                },
            )
        })
        .filter(|(gain, ..)| *gain > min_gain)
        .max_by(|first, second| first.0.total_cmp(&second.0))
        .map(|(_, line, placement)| (line, placement))
}

/// Pixels next to an edge glyph's stroke. Edges there are already drawn, so
/// glyphs follow an edge one stroke length apart instead of piling up.
struct Claimed {
    width: u32,
    height: u32,
    stamp_size: [u32; 2],
    pixels: Vec<bool>,
}

impl Claimed {
    fn new(width: u32, height: u32, stamp_size: [u32; 2]) -> Self {
        Self {
            width,
            height,
            stamp_size,
            pixels: vec![false; (width * height) as usize],
        }
    }

    fn contains(&self, edge: &Edge) -> bool {
        self.pixels[(edge.y * self.width + edge.x) as usize]
    }

    /// Claims pixels within half a cell's width of `line`'s stroke on `edge`.
    fn claim(&mut self, line: &Line, edge: &Edge) {
        let [cell_width, cell_height] = self.stamp_size.map(|size| size as f32);
        let radius = (cell_width / 2.0).max(1.0);
        let half_length = line.length * cell_height / 2.0;
        let centre = [edge.x as f32 + 0.5, edge.y as f32 + 0.5];
        let direction = [line.angle.cos(), line.angle.sin()];
        let reach = (half_length + radius).ceil() as i32;
        let clamp = |value: i32, limit: u32| value.clamp(0, limit as i32 - 1) as u32;
        let (x_signed, y_signed) = (edge.x as i32, edge.y as i32);
        for y in
            clamp(y_signed - reach, self.height)..=clamp(y_signed + reach, self.height)
        {
            for x in clamp(x_signed - reach, self.width)
                ..=clamp(x_signed + reach, self.width)
            {
                let offset = [x as f32 + 0.5 - centre[0], y as f32 + 0.5 - centre[1]];
                let along = offset[0] * direction[0] + offset[1] * direction[1];
                let across = offset[0] * direction[1] - offset[1] * direction[0];
                let beyond = (along.abs() - half_length).max(0.0);
                if beyond.hypot(across) <= radius {
                    self.pixels[(y * self.width + x) as usize] = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;
    use crate::font_atlas::BUNDLED_FONT;

    const DEGREE: f32 = PI / 180.0;

    #[test]
    fn line_characters_are_measured_from_the_font() {
        let atlas = FontAtlas::build(BUNDLED_FONT);
        let line = |character| measure_line(&atlas, character).unwrap();
        assert!(angle_between(line('|').angle, FRAC_PI_2) < DEGREE);
        assert!(angle_between(line('-').angle, 0.0) < DEGREE);
        // `/` leans right going up, which is a negative angle with y down.
        assert!(angle_between(line('/').angle, -70.0 * DEGREE) < 10.0 * DEGREE);
        assert!(angle_between(line('\\').angle, 70.0 * DEGREE) < 10.0 * DEGREE);
        assert!(line('_').centre[1] > 0.7, "{:?}", line('_'));
        assert!(line('|').length > 0.6);
        assert!(measure_line(&atlas, 'o').is_none());
        assert!(measure_line(&atlas, '#').is_none());
        for curved in ['(', ')', '{', '}', 'j'] {
            assert!(measure_line(&atlas, curved).is_none(), "{curved}");
        }
    }

    #[test]
    fn angles_compare_regardless_of_direction() {
        assert!(angle_between(0.0, PI) < 1e-6);
        assert!(
            (angle_between(-80.0 * DEGREE, 80.0 * DEGREE) - 20.0 * DEGREE).abs() < 1e-5
        );
    }

    #[test]
    fn a_vertical_boundary_gives_one_thin_vertical_edge() {
        let image = RgbaImage::from_fn(20, 10, |x, _| match x < 10 {
            true => Rgba([0, 0, 0, 255]),
            false => Rgba([255, 0, 0, 255]),
        });
        let edges = find_edges(&image, 1.0);
        assert!(!edges.is_empty());
        for edge in &edges {
            assert!(edge.x == 9 || edge.x == 10, "{edge:?}");
            assert!(angle_between(edge.angle, FRAC_PI_2) < DEGREE, "{edge:?}");
        }
        assert!(edges.len() <= 10, "{} edges, not thinned", edges.len());
    }

    #[test]
    fn colours_of_equal_brightness_still_make_an_edge() {
        let image = RgbaImage::from_fn(20, 10, |x, _| match x < 10 {
            true => Rgba([255, 0, 0, 255]),
            false => Rgba([0, 0, 255, 255]),
        });
        assert!(!find_edges(&image, 1.0).is_empty());
    }
}
