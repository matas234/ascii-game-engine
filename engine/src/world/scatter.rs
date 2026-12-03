use std::collections::HashMap;

use glam::{IVec3, Vec2, Vec3};

use crate::world::model::{Model, Vertex};

// Candidates tried per point kept. More gives a more even spread.
const CANDIDATES_PER_POINT: f32 = 8.0;
const SEED: u64 = 0x9e37_79b9_7f4a_7c15;

/// A point fixed to a model's surface, in the model's own space.
#[derive(Clone, Copy, Debug)]
pub struct SurfacePoint {
    pub position: Vec3,
    pub normal: Vec3,
    /// Texture coordinates, which patterns on the surface follow.
    pub uv: Vec2,
    pub colour: Vec3,
    pub anchor: Anchor,
}

/// The triangle a point lies on and its weights for the corners, so the point
/// can follow the triangle when the model is posed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Anchor {
    pub triangle: usize,
    pub weights: [f32; 3],
}

/// The points where `triangles`, a posed copy of the model's triangles in the
/// same order, put them.
pub fn posed_points(
    points: &[SurfacePoint],
    triangles: &[[Vertex; 3]],
) -> Vec<SurfacePoint> {
    points
        .iter()
        .map(|point| {
            let Anchor { triangle, weights } = point.anchor;
            SurfacePoint {
                position: blend(&triangles[triangle], weights, |vertex| {
                    vertex.position
                }),
                normal: blend(&triangles[triangle], weights, |vertex| vertex.normal)
                    .normalize_or(Vec3::Z),
                ..*point
            }
        })
        .collect()
}

fn blend(
    triangle: &[Vertex; 3],
    weights: [f32; 3],
    value: fn(&Vertex) -> Vec3,
) -> Vec3 {
    (0..3)
        .map(|corner| value(&triangle[corner]) * weights[corner])
        .sum()
}

/// Points spread evenly over the model's surface, no two closer than
/// `spacing`. Random candidates are kept in random order unless one already
/// kept is too close, which leaves no clumps and no large gaps.
pub fn scatter(model: &Model, spacing: f32) -> Vec<SurfacePoint> {
    let mut random = Random(SEED);
    let mut candidates = candidates(model, spacing, &mut random);
    random.shuffle(&mut candidates);
    let mut kept = Vec::new();
    let mut grid: HashMap<IVec3, Vec<Vec3>> = HashMap::new();
    let cell_of = |position: Vec3| (position / spacing).floor().as_ivec3();
    for candidate in candidates {
        let cell = cell_of(candidate.position);
        if has_neighbour(&grid, cell, candidate.position, spacing) {
            continue;
        }
        grid.entry(cell).or_default().push(candidate.position);
        kept.push(candidate);
    }
    kept
}

fn has_neighbour(
    grid: &HashMap<IVec3, Vec<Vec3>>,
    cell: IVec3,
    position: Vec3,
    spacing: f32,
) -> bool {
    let offsets = (-1..=1).flat_map(|x| {
        (-1..=1).flat_map(move |y| (-1..=1).map(move |z| IVec3::new(x, y, z)))
    });
    offsets
        .filter_map(|offset| grid.get(&(cell + offset)))
        .flatten()
        .any(|other| other.distance(position) < spacing)
}

/// Random points on every triangle, as many as its area calls for.
fn candidates(model: &Model, spacing: f32, random: &mut Random) -> Vec<SurfacePoint> {
    let per_area = CANDIDATES_PER_POINT / (spacing * spacing);
    let mut candidates = Vec::new();
    for (index, triangle) in model.triangles.iter().enumerate() {
        let [a, b, c] = triangle.map(|vertex| vertex.position);
        let area = (b - a).cross(c - a).length() / 2.0;
        let count = (area * per_area + random.next()) as usize;
        for _ in 0..count {
            let weights = random.barycentric();
            let anchor = Anchor {
                triangle: index,
                weights,
            };
            candidates.push(point_on(model, triangle, anchor));
        }
    }
    candidates
}

fn point_on(model: &Model, triangle: &[Vertex; 3], anchor: Anchor) -> SurfacePoint {
    let weights = anchor.weights;
    let uv = (0..3)
        .map(|corner| triangle[corner].uv * weights[corner])
        .sum();
    SurfacePoint {
        position: blend(triangle, weights, |vertex| vertex.position),
        normal: blend(triangle, weights, |vertex| vertex.normal).normalize_or(Vec3::Z),
        uv,
        colour: model.colour_at(uv),
        anchor,
    }
}

/// A small xorshift generator, so the points are the same on every run.
struct Random(u64);

impl Random {
    /// From 0 up to 1.
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Weights of a point spread evenly over a triangle.
    fn barycentric(&mut self) -> [f32; 3] {
        let root = self.next().sqrt();
        let along = self.next();
        [1.0 - root, root * (1.0 - along), root * along]
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for index in (1..items.len()).rev() {
            let other = (self.next() * (index + 1) as f32) as usize;
            items.swap(index, other.min(index));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    const FOX: &str =
        concat!(env!("CARGO_MANIFEST_DIR"), "/../game/assets/models/Fox.glb");

    #[test]
    fn points_keep_their_distance_and_cover_the_fox() {
        let fox = Model::load(Path::new(FOX), 24.0).unwrap();
        let points = scatter(&fox, 0.5);
        assert!(points.len() > 500, "{} points", points.len());
        for (index, point) in points.iter().enumerate().take(200) {
            let closest = points
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != index)
                .map(|(_, other)| other.position.distance(point.position))
                .fold(f32::MAX, f32::min);
            assert!(closest >= 0.5, "{closest}");
        }
    }

    #[test]
    fn unposed_points_stay_where_they_were_scattered() {
        let fox = Model::load(Path::new(FOX), 24.0).unwrap();
        let points = scatter(&fox, 0.5);
        let posed = posed_points(&points, &fox.triangles);
        for (point, again) in points.iter().zip(&posed) {
            assert!(point.position.distance(again.position) < 1e-4);
        }
    }

    #[test]
    fn weights_stay_inside_the_triangle() {
        let mut random = Random(SEED);
        for _ in 0..1000 {
            let weights = random.barycentric();
            assert!(weights.iter().all(|&weight| (0.0..=1.0).contains(&weight)));
            assert!((weights.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        }
    }
}
