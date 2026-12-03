use glam::{Vec2, Vec3};

use crate::world::model::Vertex;
use crate::world::scatter::SurfacePoint;
use crate::world::shapes::grid;

// World units a second squared. A unit is about 5 cm at the fox's scale, so
// this is a slow, floaty fall.
const GRAVITY: Vec3 = Vec3::new(0.0, 0.0, -60.0);
// The share of its speed a particle keeps each step.
const DAMPING: f32 = 0.98;
// More passes keep the cloth from stretching.
const PASSES: usize = 16;
// How far cloth stays off a surface it lies on.
const THICKNESS: f32 = 0.35;
// Surface points farther than this from a particle do not push it.
const REACH: f32 = 1.2;
// Passes between pushes off surfaces. Pushing on every pass costs more and
// looks the same.
const PASSES_PER_PUSH: usize = 4;

/// A sheet of particles joined by links that keep their rest lengths, moved
/// by Verlet steps. Particles can be pinned to points that move.
pub struct Cloth {
    columns: usize,
    rows: usize,
    positions: Vec<Vec3>,
    previous: Vec<Vec3>,
    pinned: Vec<bool>,
    links: Vec<Link>,
}

struct Link {
    first: usize,
    second: usize,
    length: f32,
}

impl Cloth {
    /// A flat sheet of `columns` by `rows` particles, from `corner` along
    /// `across` and `down`.
    pub fn new(
        columns: usize,
        rows: usize,
        corner: Vec3,
        across: Vec3,
        down: Vec3,
    ) -> Self {
        let position = |column: usize, row: usize| {
            let along = column as f32 / (columns - 1) as f32;
            let lower = row as f32 / (rows - 1) as f32;
            corner + across * along + down * lower
        };
        let positions: Vec<Vec3> = (0..rows)
            .flat_map(|row| (0..columns).map(move |column| (column, row)))
            .map(|(column, row)| position(column, row))
            .collect();
        let links = links(columns, rows, &positions);
        Self {
            columns,
            rows,
            previous: positions.clone(),
            pinned: vec![false; positions.len()],
            positions,
            links,
        }
    }

    pub fn index(&self, column: usize, row: usize) -> usize {
        row * self.columns + column
    }

    /// Holds a particle at `at` until it is pinned somewhere else.
    pub fn pin(&mut self, particle: usize, at: Vec3) {
        self.pinned[particle] = true;
        self.positions[particle] = at;
        self.previous[particle] = at;
    }

    /// Moves the cloth on by `seconds`. `wind` pushes on each part of the
    /// sheet as much as the part faces it. The cloth stays outside
    /// `surface`, points on solid things with outward normals, and above the
    /// ground.
    pub fn step(&mut self, seconds: f32, wind: Vec3, surface: &[SurfacePoint]) {
        let normals = self.normals();
        for particle in 0..self.positions.len() {
            if self.pinned[particle] {
                continue;
            }
            let normal = normals[particle];
            let push = GRAVITY + normal * normal.dot(wind);
            let position = self.positions[particle];
            let velocity = (position - self.previous[particle]) * DAMPING;
            self.previous[particle] = position;
            self.positions[particle] = position + velocity + push * seconds * seconds;
        }
        let near = self.near(surface);
        for pass in 1..=PASSES {
            self.keep_link_lengths();
            if pass % PASSES_PER_PUSH == 0 {
                self.keep_outside(&near);
            }
        }
    }

    fn keep_link_lengths(&mut self) {
        for link in &self.links {
            let (first, second) = (link.first, link.second);
            let weights =
                [first, second].map(|particle| !self.pinned[particle] as u8 as f32);
            let total = weights[0] + weights[1];
            if total == 0.0 {
                continue;
            }
            let apart = self.positions[second] - self.positions[first];
            let length = apart.length().max(1e-6);
            let correction = apart * ((length - link.length) / length / total);
            self.positions[first] += correction * weights[0];
            self.positions[second] -= correction * weights[1];
        }
    }

    /// The surface points within reach of the cloth's bounds.
    fn near(&self, surface: &[SurfacePoint]) -> Vec<SurfacePoint> {
        let (low, high) = self.positions.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(low, high), &position| (low.min(position), high.max(position)),
        );
        let (low, high) = (low - REACH, high + REACH);
        surface
            .iter()
            .filter(|point| {
                point.position.cmpge(low).all() && point.position.cmple(high).all()
            })
            .copied()
            .collect()
    }

    fn keep_outside(&mut self, surface: &[SurfacePoint]) {
        for particle in 0..self.positions.len() {
            if self.pinned[particle] {
                continue;
            }
            let position = &mut self.positions[particle];
            position.z = position.z.max(THICKNESS);
            if let Some(nearest) = nearest(surface, *position) {
                let depth = (*position - nearest.position).dot(nearest.normal);
                if depth < THICKNESS {
                    *position += nearest.normal * (THICKNESS - depth);
                }
            }
        }
    }

    /// Each particle's normal, from the particles on either side of it.
    fn normals(&self) -> Vec<Vec3> {
        let at = |column: usize, row: usize| self.positions[self.index(column, row)];
        (0..self.rows)
            .flat_map(|row| (0..self.columns).map(move |column| (column, row)))
            .map(|(column, row)| {
                let left = at(column.saturating_sub(1), row);
                let right = at((column + 1).min(self.columns - 1), row);
                let above = at(column, row.saturating_sub(1));
                let below = at(column, (row + 1).min(self.rows - 1));
                (right - left).cross(above - below).normalize_or(Vec3::Z)
            })
            .collect()
    }

    /// The sheet as triangles, the same ones in the same order every frame,
    /// so points scattered on it once stay on it. Its uv runs from 0 to 1
    /// across and down.
    pub fn triangles(&self) -> Vec<[Vertex; 3]> {
        let normals = self.normals();
        let vertex = |column: u32, row: u32| {
            let index = self.index(column as usize, row as usize);
            let size = Vec2::new((self.columns - 1) as f32, (self.rows - 1) as f32);
            Vertex {
                position: self.positions[index],
                normal: normals[index],
                uv: Vec2::new(column as f32, row as f32) / size,
            }
        };
        grid(self.columns as u32 - 1, self.rows as u32 - 1, vertex)
    }
}

/// Links to the next particle across and down, the diagonals, and the
/// particles two away, which keep the sheet from folding too sharply.
fn links(columns: usize, rows: usize, positions: &[Vec3]) -> Vec<Link> {
    let offsets = [(1, 0), (0, 1), (1, 1), (1, -1), (2, 0), (0, 2)];
    let mut links = Vec::new();
    for row in 0..rows as i32 {
        for column in 0..columns as i32 {
            for (across, down) in offsets {
                let (other_column, other_row) = (column + across, row + down);
                let inside = (0..columns as i32).contains(&other_column)
                    && (0..rows as i32).contains(&other_row);
                if !inside {
                    continue;
                }
                let first = (row * columns as i32 + column) as usize;
                let second = (other_row * columns as i32 + other_column) as usize;
                let length = positions[first].distance(positions[second]);
                links.push(Link {
                    first,
                    second,
                    length,
                });
            }
        }
    }
    links
}

fn nearest(surface: &[SurfacePoint], position: Vec3) -> Option<&SurfacePoint> {
    surface
        .iter()
        .map(|point| (point, point.position.distance_squared(position)))
        .filter(|(_, distance)| *distance < REACH * REACH)
        .min_by(|first, second| first.1.total_cmp(&second.1))
        .map(|(point, _)| point)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::scatter::Anchor;

    const STEP: f32 = 1.0 / 60.0;

    fn hanging() -> Cloth {
        let top = Vec3::new(0.0, 0.0, 10.0);
        let mut cloth = Cloth::new(5, 5, top, Vec3::X * 4.0, Vec3::Y * 4.0);
        for column in 0..5 {
            let index = cloth.index(column, 0);
            let at = cloth.positions[index];
            cloth.pin(index, at);
        }
        cloth
    }

    #[test]
    fn a_pinned_sheet_falls_to_hang_without_stretching() {
        let mut cloth = hanging();
        for _ in 0..600 {
            cloth.step(STEP, Vec3::ZERO, &[]);
        }
        let bottom = cloth.positions[cloth.index(2, 4)];
        assert!(bottom.z < 7.0, "the bottom hangs down: {bottom}");
        assert_eq!(
            cloth.positions[cloth.index(2, 0)],
            Vec3::new(2.0, 0.0, 10.0)
        );
        let top_to_bottom = bottom.distance(cloth.positions[cloth.index(2, 0)]);
        assert!((top_to_bottom - 4.0).abs() < 0.4, "{top_to_bottom}");
    }

    #[test]
    fn cloth_rests_on_a_surface_below_it() {
        let mut cloth = Cloth::new(3, 3, Vec3::new(0.0, 0.0, 5.0), Vec3::X, Vec3::Y);
        let table = [Vec3::new(0.5, 0.5, 4.0)].map(|position| SurfacePoint {
            position,
            normal: Vec3::Z,
            uv: Vec2::ZERO,
            colour: Vec3::ONE,
            anchor: Anchor::default(),
        });
        for _ in 0..300 {
            cloth.step(STEP, Vec3::ZERO, &table);
        }
        let centre = cloth.positions[cloth.index(1, 1)];
        assert!(centre.z >= 4.0 + THICKNESS - 1e-3, "{centre}");
    }

    #[test]
    fn the_sheet_has_two_triangles_per_cell() {
        let cloth = hanging();
        assert_eq!(cloth.triangles().len(), 4 * 4 * 2);
    }
}
