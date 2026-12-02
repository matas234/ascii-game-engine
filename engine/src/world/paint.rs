use glam::{Vec2, Vec3};
use serde::Deserialize;

use crate::world::kinds::colour;
use crate::world::material::Sample;

/// The colour of a grid material at one point of its surface. The backdrop
/// paints a fine image with it, and the image converter picks the glyphs, so
/// a paint draws the look and the cells give it structure.
pub trait Paint {
    fn colour(&self, sample: &Sample) -> Vec3;
}

/// A repeatable number from 0 up to 1 for the cell a point is in. Integer
/// mixing keeps it even far from the origin, where a hash built on `sin`
/// repeats in bands.
pub fn cell_noise(point: Vec2) -> f32 {
    let [x, y] = point
        .floor()
        .as_ivec2()
        .to_array()
        .map(|value| value as u32);
    let mut mixed = x.wrapping_mul(0x8da6_b343) ^ y.wrapping_mul(0xd816_3841);
    mixed ^= mixed >> 13;
    mixed = mixed.wrapping_mul(0x5bd1_e995);
    mixed ^= mixed >> 15;
    (mixed & 0x00ff_ffff) as f32 / 16_777_216.0
}

// Light never takes a painted surface all the way to black.
const SHADOWED: f32 = 0.35;

pub fn lit(colour: Vec3, sample: &Sample) -> Vec3 {
    colour * (SHADOWED + (1.0 - SHADOWED) * sample.light)
}

/// Where a point is on screen, in cells: one character wide and one tall.
/// The cells are fixed to the world, so patterns drawn in them stay put.
pub fn in_cells(sample: &Sample) -> Vec2 {
    let seen = sample.axes.on_screen(sample.position);
    Vec2::new(seen.x / sample.character_width, seen.y)
}

// Tufts per cell across and down, and the share of sites with a tuft.
const TUFTS_PER_CELL: Vec2 = Vec2::new(1.0, 1.0);
const TUFT_CHANCE: f32 = 0.35;
// The bare turf between tufts, against a lit tuft.
const TURF_FLOOR: f32 = 0.04;
// Stones per cell across and down, and the share of sites with a stone.
const STONES_PER_CELL: Vec2 = Vec2::new(3.0, 3.0);
const STONE_CHANCE: f32 = 0.12;
const DIRT_FLOOR: f32 = 0.1;
const DIRT_VARIETY: f32 = 0.15;

/// How bright turf is at a point, in cells. A tuft is one or two short
/// strokes in the top half of a cell, which the converter draws as `'` or `"`.
pub fn turf_shade(cells: Vec2) -> f32 {
    let site = cells * TUFTS_PER_CELL;
    let inside = site - site.floor();
    let kind = cell_noise(site);
    if kind >= TUFT_CHANCE || inside.y < 0.45 {
        return TURF_FLOOR;
    }
    let strokes: &[f32] = if kind < TUFT_CHANCE / 2.0 {
        &[0.5]
    } else {
        &[0.3, 0.7]
    };
    let in_stroke = strokes.iter().any(|&x| (inside.x - x).abs() < 0.1);
    if in_stroke { 1.0 } else { TURF_FLOOR }
}

/// How bright dirt is at a point, in cells: packed earth whose shade changes
/// from cell to cell, with a few stones.
pub fn dirt_shade(cells: Vec2) -> f32 {
    let floor = DIRT_FLOOR + DIRT_VARIETY * cell_noise(cells + Vec2::splat(7.0));
    let site = cells * STONES_PER_CELL;
    let stone = cell_noise(site + Vec2::splat(31.0)) < STONE_CHANCE;
    let inside = site - site.floor();
    let in_stone = (inside - 0.5).length() < 0.2;
    if stone && in_stone { 1.0 } else { floor }
}

/// Short grass: sparse tufts in the surface's colour.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turf {}

impl Paint for Turf {
    fn colour(&self, sample: &Sample) -> Vec3 {
        lit(sample.colour * turf_shade(in_cells(sample)), sample)
    }
}

/// Packed earth with a few stones, in the surface's colour.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dirt {}

impl Paint for Dirt {
    fn colour(&self, sample: &Sample) -> Vec3 {
        lit(sample.colour * dirt_shade(in_cells(sample)), sample)
    }
}

/// Courses of bricks or tiles that line up with the cells: each course is
/// one cell tall, joints fall at the bottom of the cell, and every other
/// course is shifted by half a brick. The joints are the bright part, so the
/// converter draws the courses as lines such as `_` and `|`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Courses {
    #[serde(deserialize_with = "colour")]
    pub brick: Vec3,
    #[serde(deserialize_with = "colour")]
    pub joint: Vec3,
    /// Bricks are this many cells wide.
    pub cells_wide: f32,
}

// The joint's thickness, as a share of a cell.
const JOINT: f32 = 0.18;

impl Paint for Courses {
    fn colour(&self, sample: &Sample) -> Vec3 {
        let cells = in_cells(sample);
        let course = cells.y.floor();
        let along = cells.x / self.cells_wide + 0.5 * course.rem_euclid(2.0);
        let in_course = cells.y - course;
        let across_brick = (along - along.floor()) * self.cells_wide;
        let joint = in_course < JOINT || across_brick < JOINT;
        lit(if joint { self.joint } else { self.brick }, sample)
    }
}

#[cfg(test)]
mod tests {
    use crate::Camera;
    use glam::Quat;

    use super::*;
    use crate::world::occlusion::ViewAxes;

    fn sample(position: Vec3) -> Sample<'static> {
        Sample {
            position,
            normal: Vec3::Z,
            uv: Vec2::ZERO,
            colour: Vec3::ONE,
            light: 1.0,
            time: 0.0,
            axes: ViewAxes::of(&Camera::default()),
            turn: Quat::IDENTITY,
            character_width: 0.5,
            actors: &[],
        }
    }

    #[test]
    fn cell_noise_spreads_evenly_far_from_the_origin() {
        let far = (0..1000).map(|step| Vec2::new(5000.0 + step as f32, 3000.0));
        let average = far.map(cell_noise).sum::<f32>() / 1000.0;
        assert!((average - 0.5).abs() < 0.05, "{average}");
    }

    #[test]
    fn course_joints_fall_at_the_bottom_of_each_cell() {
        let courses = Courses {
            brick: Vec3::ONE,
            joint: Vec3::ZERO,
            cells_wide: 3.0,
        };
        // Looking straight down, a cell is 0.5 across and 1 tall.
        let joint = courses.colour(&sample(Vec3::new(0.75, 2.05, 0.0)));
        let brick = courses.colour(&sample(Vec3::new(0.75, 2.5, 0.0)));
        assert_eq!(joint, Vec3::ZERO);
        assert_eq!(brick, Vec3::ONE);
    }
}
