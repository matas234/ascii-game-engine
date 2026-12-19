use engine::asset::{Level, Vertex};
use engine::prelude::*;

const HALF_SIDE_METRES: f32 = 20.0;
const CELLS_PER_METRE: f32 = 10.0;
const CELLS: usize = (2.0 * HALF_SIDE_METRES * CELLS_PER_METRE) as usize;
const GROUND: [&str; 4] = ["flagstone", "turf", "dirt", "marble"];
const HIGHEST_GROUND: f32 = 1.0;
// Anything between a knee and a head above the ground is in the way.
const OBSTACLE_HEIGHTS: std::ops::Range<f32> = 0.35..1.7;

/// Where a person can stand in a level, worked out from its triangles.
pub struct Walkable {
    ground: Vec<Option<f32>>,
    blocked: Vec<bool>,
}

impl Walkable {
    pub fn new(level: &Level) -> Self {
        let mut walkable = Self {
            ground: vec![None; CELLS * CELLS],
            blocked: vec![false; CELLS * CELLS],
        };
        points(level, |material| GROUND.contains(&material))
            .for_each(|point| walkable.raise_ground(point));
        points(level, |material| material != "water")
            .for_each(|point| walkable.block(point));
        walkable
    }

    /// Height of the ground, or `None` where nobody can stand.
    pub fn height(&self, at: Vec2) -> Option<f32> {
        let cell = cell(at)?;
        self.ground[cell].filter(|_| !self.blocked[cell])
    }

    fn raise_ground(&mut self, point: Vec3) {
        let Some(cell) = cell(point.truncate()) else {
            return;
        };
        if point.z < HIGHEST_GROUND {
            let ground = self.ground[cell].unwrap_or(point.z);
            self.ground[cell] = Some(ground.max(point.z));
        }
    }

    fn block(&mut self, point: Vec3) {
        let Some(cell) = cell(point.truncate()) else {
            return;
        };
        let above = self.ground[cell].map(|ground| point.z - ground);
        self.blocked[cell] |=
            above.is_some_and(|above| OBSTACLE_HEIGHTS.contains(&above));
    }
}

fn cell(at: Vec2) -> Option<usize> {
    let [column, row] = ((at + HALF_SIDE_METRES) * CELLS_PER_METRE)
        .floor()
        .to_array();
    let inside = 0.0..CELLS as f32;
    let is_inside = inside.contains(&column) && inside.contains(&row);
    is_inside.then_some(row as usize * CELLS + column as usize)
}

/// Points close together on every face with a wanted material.
fn points(level: &Level, wanted: impl Fn(&str) -> bool) -> impl Iterator<Item = Vec3> {
    let parts = level.objects.iter().flat_map(|object| {
        let matrix = object.transform.matrix();
        let parts = level.models[object.model].parts();
        parts.iter().map(move |part| (matrix, part))
    });
    parts
        .filter(move |(_, part)| wanted(&part.material))
        .flat_map(|(matrix, part)| {
            let place = move |vertex: Vertex| matrix.transform_point3(vertex.position);
            part.triangles()
                .flat_map(move |triangle| points_on(triangle.map(place)))
        })
}

fn points_on([a, b, c]: [Vec3; 3]) -> impl Iterator<Item = Vec3> {
    let longest = (b - a).length().max((c - a).length()).max((c - b).length());
    let steps = (longest * CELLS_PER_METRE * 1.5).ceil().max(1.0) as u32;
    (0..=steps).flat_map(move |i| {
        (0..=steps - i).map(move |j| {
            let [along, across] = [i, j].map(|step| step as f32 / steps as f32);
            a + (b - a) * along + (c - a) * across
        })
    })
}
