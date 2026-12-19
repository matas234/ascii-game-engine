use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use glam::{IVec2, Vec2, Vec3};

/// The ground of each material that was asked about, so that only the first question
/// has to look at every triangle.
#[derive(Default)]
pub(super) struct Grounds(Mutex<HashMap<String, Ground>>);

impl Grounds {
    /// `triangles` tells what the ground is made of when it is not known yet.
    pub fn height(
        &self,
        material: &str,
        at: Vec2,
        triangles: impl FnOnce() -> Vec<[Vec3; 3]>,
    ) -> Option<f32> {
        let mut known = self.lock();
        if let Some(ground) = known.get(material) {
            return ground.height(at);
        }
        let ground = Ground::new(triangles());
        let height = ground.height(at);
        known.insert(material.to_owned(), ground);
        height
    }

    /// Looks again next time, because something with these materials came or went.
    pub fn forget<'a>(&self, materials: impl Iterator<Item = &'a str>) {
        let mut known = self.lock();
        for material in materials {
            known.remove(material);
        }
    }

    // What is in the map is whole at any time, so a panic elsewhere does no harm.
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Ground>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Clone for Grounds {
    /// The clone works out its own when it is asked.
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// Triangles seen from above, sorted into the cells of a board.
struct Ground {
    triangles: Vec<[Vec3; 3]>,
    lowest: Vec2,
    cell: Vec2,
    /// Cells along each side.
    side: usize,
    /// The triangles over each cell, row by row.
    cells: Vec<Vec<u32>>,
}

const MOST_CELLS_ALONG: usize = 512;

impl Ground {
    fn new(triangles: Vec<[Vec3; 3]>) -> Self {
        let corners = || triangles.iter().flatten().map(|corner| corner.truncate());
        let lowest = corners().reduce(Vec2::min).unwrap_or_default();
        let highest = corners().reduce(Vec2::max).unwrap_or_default();
        // About one triangle to a cell.
        let side = triangles.len().isqrt().clamp(1, MOST_CELLS_ALONG);
        let mut ground = Self {
            triangles,
            lowest,
            cell: ((highest - lowest) / side as f32).max(Vec2::splat(1e-3)),
            side,
            cells: vec![Vec::new(); side * side],
        };
        (0..ground.triangles.len()).for_each(|number| ground.sort_in(number));
        ground
    }

    fn sort_in(&mut self, number: usize) {
        let [a, b, c] = self.triangles[number].map(Vec3::truncate);
        let low = self.cell_at(a.min(b).min(c));
        let high = self.cell_at(a.max(b).max(c));
        let rows = low.y..=high.y;
        let cells = rows.flat_map(|y| (low.x..=high.x).map(move |x| IVec2::new(x, y)));
        for cell in cells {
            let place = self.place_of(cell);
            self.cells[place].push(number as u32);
        }
    }

    /// The nearest cell of the board.
    fn cell_at(&self, at: Vec2) -> IVec2 {
        let cell = ((at - self.lowest) / self.cell).floor().as_ivec2();
        cell.clamp(IVec2::ZERO, IVec2::splat(self.side as i32 - 1))
    }

    fn place_of(&self, cell: IVec2) -> usize {
        cell.y as usize * self.side + cell.x as usize
    }

    fn height(&self, at: Vec2) -> Option<f32> {
        let over = &self.cells[self.place_of(self.cell_at(at))];
        over.iter()
            .filter_map(|&number| height_on(&self.triangles[number as usize], at))
            .reduce(f32::max)
    }
}

/// How high a triangle is over a point, if it lies over it.
fn height_on([a, b, c]: &[Vec3; 3], at: Vec2) -> Option<f32> {
    // Keeps rounding from leaving a gap on the seam between two triangles.
    const SLACK: f32 = 1e-4;
    let (across, down) = ((b - a).truncate(), (c - a).truncate());
    let area = across.perp_dot(down);
    let from_a = at - a.truncate();
    // Cramer's rule for from_a = u * across + v * down. A wall has no area from above.
    let u = from_a.perp_dot(down) / area;
    let v = across.perp_dot(from_a) / area;
    let is_over = area != 0.0 && u >= -SLACK && v >= -SLACK && u + v <= 1.0 + SLACK;
    is_over.then_some(a.z + (b.z - a.z) * u + (c.z - a.z) * v)
}

#[cfg(test)]
mod tests {
    use glam::{vec2, vec3};

    use super::*;

    /// A square that rises towards the east, `height` up at the origin.
    fn slope(height: f32) -> [[Vec3; 3]; 2] {
        let corners = [(-4.0, -4.0), (4.0, -4.0), (4.0, 4.0), (-4.0, 4.0)];
        let [a, b, c, d] = corners.map(|(x, y)| vec3(x, y, height + x * 0.5));
        [[a, b, c], [a, c, d]]
    }

    #[test]
    fn the_highest_triangle_over_a_point_counts() {
        let ground = Ground::new([slope(0.0), slope(1.0)].concat());
        let is_near = |at, wanted: f32| {
            ground
                .height(at)
                .is_some_and(|height| (height - wanted).abs() < 1e-4)
        };
        assert!(is_near(vec2(2.0, 0.0), 2.0));
        assert!(is_near(vec2(2.0, 2.0), 2.0));
        assert_eq!(ground.height(vec2(4.5, 0.0)), None);
    }

    #[test]
    fn walls_and_empty_ground_have_no_height() {
        let wall = [Vec3::ZERO, Vec3::X, Vec3::Z];
        assert_eq!(Ground::new(vec![wall]).height(vec2(0.5, 0.0)), None);
        assert_eq!(Ground::new(Vec::new()).height(Vec2::ZERO), None);
    }

    #[test]
    fn many_triangles_are_found_wherever_they_are() {
        let tile = |x: i32, y: i32| {
            let corner = vec3(x as f32, y as f32, (x * 100 + y) as f32);
            [corner, corner + Vec3::X, corner + Vec3::Y]
        };
        let tiles = (0..40).flat_map(|x| (0..40).map(move |y| tile(x, y)));
        let ground = Ground::new(tiles.collect());
        for (x, y) in [(0, 0), (39, 39), (7, 31)] {
            let at = vec2(x as f32 + 0.25, y as f32 + 0.25);
            assert_eq!(ground.height(at), Some((x * 100 + y) as f32));
        }
    }
}
