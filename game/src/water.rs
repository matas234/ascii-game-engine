use engine::glam::{Vec2, Vec3};

use crate::model::Vertex;

// World units a second. Steps must stay well under one cell per step.
const WAVE_SPEED: f32 = 5.0;
// The share of its speed the surface keeps each second.
const CALMING: f32 = 0.35;

/// A round pond whose surface moves by the wave equation over a grid of
/// heights. The water at the shore stays still, so waves reflect there.
pub struct Water {
    centre: Vec2,
    radius: f32,
    level: f32,
    cell: f32,
    /// Cells across the square around the pond, which is also the number of
    /// rows.
    size: usize,
    heights: Vec<f32>,
    speeds: Vec<f32>,
}

impl Water {
    pub fn new(centre: Vec2, radius: f32, level: f32, cell: f32) -> Self {
        let size = (radius * 2.0 / cell).ceil() as usize + 1;
        Self {
            centre,
            radius,
            level,
            cell,
            size,
            heights: vec![0.0; size * size],
            speeds: vec![0.0; size * size],
        }
    }

    pub fn level(&self) -> f32 {
        self.level
    }

    /// Whether the point on the ground is under the water.
    pub fn covers(&self, point: Vec2) -> bool {
        point.distance(self.centre) < self.radius
    }

    fn corner(&self) -> Vec2 {
        self.centre - Vec2::splat(self.radius)
    }

    fn ground_at(&self, column: usize, row: usize) -> Vec2 {
        self.corner() + Vec2::new(column as f32, row as f32) * self.cell
    }

    fn is_open(&self, column: usize, row: usize) -> bool {
        let inside_grid =
            (1..self.size - 1).contains(&column) && (1..self.size - 1).contains(&row);
        inside_grid && self.covers(self.ground_at(column, row))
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
        if column >= self.size || row >= self.size || !self.is_open(column, row) {
            return;
        }
        let distance = self.ground_at(column, row).distance(point);
        let falloff = (1.0 - distance / reach).max(0.0);
        self.heights[row * self.size + column] -= depth * falloff * falloff;
    }

    /// Moves the waves on by `seconds`.
    pub fn step(&mut self, seconds: f32) {
        let calming = CALMING.powf(seconds);
        let pull = WAVE_SPEED * WAVE_SPEED / (self.cell * self.cell);
        for row in 0..self.size {
            for column in 0..self.size {
                let index = row * self.size + column;
                if !self.is_open(column, row) {
                    continue;
                }
                let around = self.heights[index - 1]
                    + self.heights[index + 1]
                    + self.heights[index - self.size]
                    + self.heights[index + self.size];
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
    /// order every frame. Its uv runs from 0 to 1 across the square around
    /// the pond.
    pub fn triangles(&self) -> Vec<[Vertex; 3]> {
        let mut triangles = Vec::new();
        for row in 0..self.size - 1 {
            for column in 0..self.size - 1 {
                let cell = [(0, 0), (1, 0), (1, 1), (0, 1)]
                    .map(|(right, up)| (column + right, row + up));
                if !cell
                    .iter()
                    .all(|&(column, row)| self.covers(self.ground_at(column, row)))
                {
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
            let column = column.min(self.size - 1);
            let row = row.min(self.size - 1);
            self.heights[row * self.size + column]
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
            uv: Vec2::new(column as f32, row as f32) / (self.size - 1) as f32,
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
        water.heights[cell.y as usize * water.size + cell.x as usize]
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
