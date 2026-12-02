use engine::glam::{Vec2, Vec3};
use engine::world::material::Sample;
use engine::world::paint::{Paint, cell_noise, in_cells, lit};

/// Whether a point on the ground lies on a ring around the origin.
pub fn on_ring(ground: Vec2, radius: f32, width: f32) -> bool {
    (ground.length() - radius).abs() < width / 2.0
}

/// Turf with a ring of dirt path through it.
pub struct Ground {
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
        let cells = in_cells(sample);
        let colour = match self.on_path(sample.position.truncate()) {
            true => self.dirt * self.dirt(cells),
            false => self.turf * self.turf(cells),
        };
        lit(colour, sample)
    }
}

#[cfg(test)]
mod tests {
    use engine::Camera;
    use engine::glam::Quat;
    use engine::world::occlusion::ViewAxes;

    use super::*;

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
    fn the_path_is_dirt_and_the_rest_is_turf() {
        let ground = Ground {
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
}
