use glam::Vec3;

use super::Part;

/// A ball around a model at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bounds {
    pub centre: Vec3,
    pub radius: f32,
    /// Of the box around the model, without any reach of its animations.
    pub size: Vec3,
}

// An animation can reach past the pose the bounds are measured in.
const ANIMATED_REACH: f32 = 1.5;

impl Bounds {
    pub fn around(parts: &[Part], is_animated: bool) -> Self {
        let positions = || {
            let vertices = parts.iter().flat_map(|part| &part.vertices);
            vertices.map(|vertex| vertex.position)
        };
        let lowest = positions().reduce(Vec3::min).unwrap_or_default();
        let highest = positions().reduce(Vec3::max).unwrap_or_default();
        let reach = if is_animated { ANIMATED_REACH } else { 1.0 };
        Self {
            centre: (lowest + highest) / 2.0,
            radius: lowest.distance(highest) / 2.0 * reach,
            size: highest - lowest,
        }
    }
}
