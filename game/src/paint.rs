use engine::glam::{Vec2, Vec3};

use crate::material::Sample;

/// The colour of a grid material at one point of its surface. The backdrop
/// paints a fine image with it, and the image converter picks the glyphs, so
/// a paint draws the look and the cells give it structure.
pub trait Paint {
    fn colour(&self, sample: &Sample) -> Vec3;
}

/// A repeatable number from 0 up to 1 for the cell a point is in. Integer
/// mixing keeps it even far from the origin, where a hash built on `sin`
/// repeats in bands.
fn cell_noise(point: Vec2) -> f32 {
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

fn lit(colour: Vec3, sample: &Sample) -> Vec3 {
    colour * (SHADOWED + (1.0 - SHADOWED) * sample.light)
}

/// Where a point is on screen, in cells: one character wide and one tall.
/// The cells are fixed to the world, so patterns drawn in them stay put.
fn in_cells(sample: &Sample, character_width: f32) -> Vec2 {
    let seen = sample.axes.on_screen(sample.position);
    Vec2::new(seen.x / character_width, seen.y)
}

/// Whether a point on the ground lies on a ring around the origin.
pub fn on_ring(ground: Vec2, radius: f32, width: f32) -> bool {
    (ground.length() - radius).abs() < width / 2.0
}

/// Turf with a ring of dirt path through it.
pub struct Ground {
    pub character_width: f32,
    pub turf: Vec3,
    pub dirt: Vec3,
    pub path_radius: f32,
    pub path_width: f32,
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

impl Ground {
    pub fn on_path(&self, ground: Vec2) -> bool {
        on_ring(ground, self.path_radius, self.path_width)
    }

    /// A tuft is one or two short strokes in the top half of a cell, which
    /// the converter draws as `'` or `"`.
    fn turf(&self, cells: Vec2) -> f32 {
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

    /// Packed earth whose shade changes from cell to cell, with a few stones.
    fn dirt(&self, cells: Vec2) -> f32 {
        let floor = DIRT_FLOOR + DIRT_VARIETY * cell_noise(cells + Vec2::splat(7.0));
        let site = cells * STONES_PER_CELL;
        let stone = cell_noise(site + Vec2::splat(31.0)) < STONE_CHANCE;
        let inside = site - site.floor();
        let in_stone = (inside - 0.5).length() < 0.2;
        if stone && in_stone { 1.0 } else { floor }
    }
}

impl Paint for Ground {
    fn colour(&self, sample: &Sample) -> Vec3 {
        let cells = in_cells(sample, self.character_width);
        let colour = match self.on_path(sample.position.truncate()) {
            true => self.dirt * self.dirt(cells),
            false => self.turf * self.turf(cells),
        };
        lit(colour, sample)
    }
}

/// Courses of bricks or tiles that line up with the cells: each course is
/// one cell tall, joints fall at the bottom of the cell, and every other
/// course is shifted by half a brick. The joints are the bright part, so the
/// converter draws the courses as lines such as `_` and `|`.
pub struct Courses {
    pub character_width: f32,
    pub brick: Vec3,
    pub joint: Vec3,
    /// Bricks are this many cells wide.
    pub cells_wide: f32,
}

// The joint's thickness, as a share of a cell.
const JOINT: f32 = 0.18;

impl Paint for Courses {
    fn colour(&self, sample: &Sample) -> Vec3 {
        let cells = in_cells(sample, self.character_width);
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
    use engine::Camera;

    use super::*;
    use crate::occlusion::ViewAxes;

    fn sample(position: Vec3) -> Sample {
        Sample {
            position,
            normal: Vec3::Z,
            uv: Vec2::ZERO,
            colour: Vec3::ONE,
            light: 1.0,
            time: 0.0,
            axes: ViewAxes::of(&Camera::default()),
        }
    }

    #[test]
    fn the_path_is_dirt_and_the_rest_is_turf() {
        let ground = Ground {
            character_width: 0.5,
            turf: Vec3::Y,
            dirt: Vec3::X,
            path_radius: 10.0,
            path_width: 2.0,
        };
        let on_path = ground.colour(&sample(Vec3::new(10.0, 0.0, 0.0)));
        let off_path = ground.colour(&sample(Vec3::new(3.0, 0.0, 0.0)));
        assert!(on_path.x > 0.0 && on_path.y == 0.0);
        assert!(off_path.y > 0.0 && off_path.x == 0.0);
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
            character_width: 0.5,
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
