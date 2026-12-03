use std::collections::HashMap;

use glam::{IVec2, Vec2, Vec3};

use crate::world::occlusion::barycentric;

/// A level's surfaces that face up enough to stand on, sorted into squares
/// of the ground, to find the ground under a point.
pub struct Heights {
    squares: HashMap<IVec2, Vec<[Vec3; 3]>>,
}

// Surfaces steeper than this, as the upward part of their normal, are walls.
const MIN_UPWARD: f32 = 0.5;
// The side of a square of the ground, in world units.
const SQUARE: f32 = 4.0;

impl Heights {
    pub fn new(triangles: impl IntoIterator<Item = [Vec3; 3]>) -> Self {
        let mut squares: HashMap<IVec2, Vec<[Vec3; 3]>> = HashMap::new();
        for triangle in triangles.into_iter().filter(faces_up) {
            for square in squares_under(&triangle) {
                squares.entry(square).or_default().push(triangle);
            }
        }
        Self { squares }
    }

    /// The height of the highest surface under `point` that is no more than
    /// `climb` above it, so a step up a slope counts and a roof does not.
    pub fn ground_under(&self, point: Vec3, climb: f32) -> Option<f32> {
        let ground = point.truncate();
        let square = (ground / SQUARE).floor().as_ivec2();
        let reach = point.z + climb;
        self.squares
            .get(&square)?
            .iter()
            .filter_map(|&triangle| height_at(ground, triangle))
            .filter(|&height| height <= reach)
            .reduce(f32::max)
    }
}

fn faces_up([a, b, c]: &[Vec3; 3]) -> bool {
    (*b - *a).cross(*c - *a).normalize_or_zero().z >= MIN_UPWARD
}

fn squares_under([a, b, c]: &[Vec3; 3]) -> impl Iterator<Item = IVec2> {
    let low = (a.min(*b).min(*c).truncate() / SQUARE).floor().as_ivec2();
    let high = (a.max(*b).max(*c).truncate() / SQUARE).floor().as_ivec2();
    (low.y..=high.y).flat_map(move |y| (low.x..=high.x).map(move |x| IVec2::new(x, y)))
}

/// The triangle's height above `ground`, if `ground` is under it.
fn height_at(ground: Vec2, triangle: [Vec3; 3]) -> Option<f32> {
    let weights = barycentric(ground, triangle)?;
    let [a, b, c] = triangle;
    Some(a.z * weights.x + b.z * weights.y + c.z * weights.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(corners: [Vec3; 4]) -> [[Vec3; 3]; 2] {
        let [a, b, c, d] = corners;
        [[a, b, c], [a, c, d]]
    }

    #[test]
    fn the_ground_follows_a_ramp_and_ignores_what_is_too_high() {
        let ramp = quad([
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(10.0, 0.0, 5.0),
            Vec3::new(10.0, 10.0, 5.0),
            Vec3::new(0.0, 10.0, 0.0),
        ]);
        let roof = quad([
            Vec3::new(0.0, 0.0, 20.0),
            Vec3::new(10.0, 0.0, 20.0),
            Vec3::new(10.0, 10.0, 20.0),
            Vec3::new(0.0, 10.0, 20.0),
        ]);
        let heights = Heights::new(ramp.into_iter().chain(roof));
        let under = |x: f32, z: f32| heights.ground_under(Vec3::new(x, 5.0, z), 1.0);
        assert_eq!(under(4.0, 2.0), Some(2.0));
        assert_eq!(under(6.0, 2.0), Some(3.0), "a step up the ramp");
        assert_eq!(under(4.0, 25.0), Some(20.0), "on the roof");
        assert_eq!(under(20.0, 0.0), None, "off the edge");
    }

    #[test]
    fn walls_are_not_ground() {
        let wall = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(10.0, 0.0, 10.0),
        ];
        assert!(Heights::new([wall]).squares.is_empty());
    }
}
