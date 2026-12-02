use glam::{Vec2, Vec3};

use crate::world::model::Vertex;
use crate::world::occlusion::barycentric;

// World units a second. Steps must stay well under one cell per step.
const WAVE_SPEED: f32 = 5.0;
// The share of its speed the surface keeps each second.
const CALMING: f32 = 0.35;

/// Water whose surface moves by the wave equation over a grid of heights.
/// The water at the shore stays still, so waves reflect there.
pub struct Water {
    corner: Vec2,
    level: f32,
    cell: f32,
    columns: usize,
    rows: usize,
    /// Whether each point of the grid is under water.
    covered: Vec<bool>,
    heights: Vec<f32>,
    speeds: Vec<f32>,
}

// How far a patch's corners may be from its average height and still be
// flat enough to hold water.
const FLAT: f32 = 0.05;

impl Water {
    /// A round pond.
    pub fn new(centre: Vec2, radius: f32, level: f32, cell: f32) -> Self {
        let corner = centre - Vec2::splat(radius);
        let size = (radius * 2.0 / cell).ceil() as usize + 1;
        Self::filled(corner, [size, size], level, cell, |point| {
            point.distance(centre) < radius
        })
    }

    /// Water filling a flat patch of triangles, its shore at the patch's
    /// edge and its level the patch's height. `None` if the patch has no
    /// triangles or is not flat.
    pub fn patch(triangles: &[[Vertex; 3]], cell: f32) -> Option<Self> {
        let corners: Vec<Vec3> = triangles
            .iter()
            .flatten()
            .map(|vertex| vertex.position)
            .collect();
        let level = corners.iter().map(|corner| corner.z).sum::<f32>()
            / corners.len().max(1) as f32;
        let flat = corners.iter().all(|corner| (corner.z - level).abs() < FLAT);
        if corners.is_empty() || !flat {
            return None;
        }
        let low = corners
            .iter()
            .fold(Vec2::MAX, |low, c| low.min(c.truncate()));
        let high = corners
            .iter()
            .fold(Vec2::MIN, |high, c| high.max(c.truncate()));
        let size = ((high - low) / cell).ceil().as_uvec2() + 1;
        let flat: Vec<[Vec3; 3]> = triangles
            .iter()
            .map(|triangle| triangle.map(|vertex| vertex.position.with_z(0.0)))
            .collect();
        let covers = |point: Vec2| {
            flat.iter()
                .any(|&triangle| barycentric(point, triangle).is_some())
        };
        let size = [size.x as usize, size.y as usize];
        Some(Self::filled(low, size, level, cell, covers))
    }

    fn filled(
        corner: Vec2,
        [columns, rows]: [usize; 2],
        level: f32,
        cell: f32,
        covers: impl Fn(Vec2) -> bool,
    ) -> Self {
        let ground_at = |index: usize| {
            let (column, row) = (index % columns, index / columns);
            corner + Vec2::new(column as f32, row as f32) * cell
        };
        Self {
            corner,
            level,
            cell,
            columns,
            rows,
            covered: (0..columns * rows)
                .map(|index| covers(ground_at(index)))
                .collect(),
            heights: vec![0.0; columns * rows],
            speeds: vec![0.0; columns * rows],
        }
    }

    pub fn level(&self) -> f32 {
        self.level
    }

    /// Whether the point on the ground is under the water: whether the grid
    /// point nearest it is.
    pub fn covers(&self, point: Vec2) -> bool {
        let nearest = ((point - self.corner) / self.cell).round();
        let inside = nearest.cmpge(Vec2::ZERO).all()
            && (nearest.x as usize) < self.columns
            && (nearest.y as usize) < self.rows;
        inside && self.covered[nearest.y as usize * self.columns + nearest.x as usize]
    }

    /// A grid point under the water, from 0 up to 1 across all of them, so
    /// a number from a hash picks one.
    pub fn covered_point(&self, share: f32) -> Option<Vec2> {
        let covered: Vec<usize> = (0..self.covered.len())
            .filter(|&index| self.covered[index])
            .collect();
        let pick = ((share * covered.len() as f32) as usize)
            .min(covered.len().checked_sub(1)?);
        let index = covered[pick];
        Some(self.ground_at(index % self.columns, index / self.columns))
    }

    fn corner(&self) -> Vec2 {
        self.corner
    }

    fn ground_at(&self, column: usize, row: usize) -> Vec2 {
        self.corner + Vec2::new(column as f32, row as f32) * self.cell
    }

    fn is_open(&self, column: usize, row: usize) -> bool {
        let inside_grid = (1..self.columns.saturating_sub(1)).contains(&column)
            && (1..self.rows.saturating_sub(1)).contains(&row);
        inside_grid && self.covered[row * self.columns + column]
    }

    /// Pushes the surface down by `depth` at a point, spread over the cells
    /// within `reach`.
    pub fn press(&mut self, point: Vec2, depth: f32, reach: f32) {
        let cells = (reach / self.cell).ceil() as i32;
        let centre = ((point - self.corner()) / self.cell).round().as_ivec2();
        for row in centre.y - cells..=centre.y + cells {
            for column in centre.x - cells..=centre.x + cells {
                self.press_cell(column, row, point, depth, reach);
            }
        }
    }

    fn press_cell(
        &mut self,
        column: i32,
        row: i32,
        point: Vec2,
        depth: f32,
        reach: f32,
    ) {
        let (Ok(column), Ok(row)) = (usize::try_from(column), usize::try_from(row))
        else {
            return;
        };
        if column >= self.columns || row >= self.rows || !self.is_open(column, row) {
            return;
        }
        let distance = self.ground_at(column, row).distance(point);
        let falloff = (1.0 - distance / reach).max(0.0);
        self.heights[row * self.columns + column] -= depth * falloff * falloff;
    }

    /// Moves the waves on by `seconds`.
    pub fn step(&mut self, seconds: f32) {
        let calming = CALMING.powf(seconds);
        let pull = WAVE_SPEED * WAVE_SPEED / (self.cell * self.cell);
        for row in 0..self.rows {
            for column in 0..self.columns {
                let index = row * self.columns + column;
                if !self.is_open(column, row) {
                    continue;
                }
                let around = self.heights[index - 1]
                    + self.heights[index + 1]
                    + self.heights[index - self.columns]
                    + self.heights[index + self.columns];
                let curve = around - 4.0 * self.heights[index];
                self.speeds[index] =
                    (self.speeds[index] + pull * curve * seconds) * calming;
            }
        }
        for (height, speed) in self.heights.iter_mut().zip(&self.speeds) {
            *height += speed * seconds;
        }
    }

    /// The surface's triangles inside the shore, the same ones in the same
    /// order every frame. Its uv runs from 0 to 1 across the rectangle
    /// around the water.
    pub fn triangles(&self) -> Vec<[Vertex; 3]> {
        let mut triangles = Vec::new();
        for row in 0..self.rows.saturating_sub(1) {
            for column in 0..self.columns.saturating_sub(1) {
                let cell = [(0, 0), (1, 0), (1, 1), (0, 1)]
                    .map(|(right, up)| (column + right, row + up));
                let wet = |&(column, row): &(usize, usize)| {
                    self.covered[row * self.columns + column]
                };
                if !cell.iter().all(wet) {
                    continue;
                }
                let [a, b, c, d] = cell.map(|(column, row)| self.vertex(column, row));
                triangles.push([a, b, c]);
                triangles.push([a, c, d]);
            }
        }
        triangles
    }

    fn vertex(&self, column: usize, row: usize) -> Vertex {
        let height = |column: usize, row: usize| {
            let column = column.min(self.columns - 1);
            let row = row.min(self.rows - 1);
            self.heights[row * self.columns + column]
        };
        let slope = Vec2::new(
            height(column + 1, row) - height(column.saturating_sub(1), row),
            height(column, row + 1) - height(column, row.saturating_sub(1)),
        ) / (2.0 * self.cell);
        Vertex {
            position: self
                .ground_at(column, row)
                .extend(self.level + height(column, row)),
            normal: Vec3::new(-slope.x, -slope.y, 1.0).normalize(),
            uv: Vec2::new(
                column as f32 / (self.columns - 1).max(1) as f32,
                row as f32 / (self.rows - 1).max(1) as f32,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;

    fn pond() -> Water {
        Water::new(Vec2::ZERO, 5.0, 1.0, 0.25)
    }

    fn height_at(water: &Water, point: Vec2) -> f32 {
        let cell = ((point - water.corner()) / water.cell).round().as_uvec2();
        water.heights[cell.y as usize * water.columns + cell.x as usize]
    }

    #[test]
    fn a_press_spreads_out_as_a_ring_and_calms() {
        let mut water = pond();
        water.press(Vec2::ZERO, 1.0, 0.6);
        let ring = Vec2::new(2.0, 0.0);
        let mut biggest = 0.0_f32;
        for _ in 0..30 {
            water.step(STEP);
            biggest = biggest.max(height_at(&water, ring).abs());
        }
        assert!(biggest > 0.01, "the wave reached the ring: {biggest}");
        for _ in 0..1200 {
            water.step(STEP);
        }
        let left = water
            .heights
            .iter()
            .map(|height| height.abs())
            .fold(0.0, f32::max);
        assert!(left < biggest / 2.0, "{left}");
    }

    #[test]
    fn a_patch_fills_its_triangles_at_their_height() {
        let vertex = |x: f32, y: f32| Vertex {
            position: Vec3::new(x, y, 2.0),
            normal: Vec3::Z,
            uv: Vec2::ZERO,
        };
        let square = [
            [vertex(0.0, 0.0), vertex(4.0, 0.0), vertex(4.0, 4.0)],
            [vertex(0.0, 0.0), vertex(4.0, 4.0), vertex(0.0, 4.0)],
        ];
        let water = Water::patch(&square, 0.5).unwrap();
        assert_eq!(water.level(), 2.0);
        assert!(water.covers(Vec2::new(2.0, 2.0)));
        assert!(!water.covers(Vec2::new(5.0, 2.0)));
        assert_eq!(water.triangles().len(), 2 * 8 * 8);
        let mut tilted = square;
        tilted[0][0].position.z = 3.0;
        assert!(Water::patch(&tilted, 0.5).is_none());
    }

    #[test]
    fn the_shore_stays_still() {
        let mut water = pond();
        water.press(Vec2::new(4.5, 0.0), 1.0, 2.0);
        for _ in 0..60 {
            water.step(STEP);
        }
        assert_eq!(height_at(&water, Vec2::new(-5.0, -5.0)), 0.0);
    }

    #[test]
    fn the_surface_keeps_its_triangles_and_stays_inside_the_shore() {
        let mut water = pond();
        let before = water.triangles();
        water.press(Vec2::ZERO, 1.0, 1.0);
        water.step(STEP);
        let after = water.triangles();
        assert_eq!(before.len(), after.len());
        let all_inside = after
            .iter()
            .flatten()
            .all(|vertex| vertex.position.truncate().length() <= 5.0);
        assert!(all_inside);
    }
}
