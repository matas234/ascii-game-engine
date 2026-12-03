use crate::Camera;
use glam::{Vec2, Vec3};

/// Where the camera sees a point: x and y across the screen in world units,
/// and z its distance towards the camera.
#[derive(Clone, Copy, Debug)]
pub struct ViewAxes {
    right: Vec3,
    up: Vec3,
    towards: Vec3,
}

impl ViewAxes {
    pub fn of(camera: &Camera) -> Self {
        let (right, up) = camera.screen_axes();
        Self {
            right,
            up,
            towards: camera.towards_camera(),
        }
    }

    pub fn towards(&self) -> Vec3 {
        self.towards
    }

    /// A world direction as seen on screen, y up, in world units.
    pub fn on_screen(&self, direction: Vec3) -> Vec2 {
        Vec2::new(direction.dot(self.right), direction.dot(self.up))
    }

    /// Back from `project`: a point from its place on screen and its
    /// distance towards the camera.
    pub fn unproject(&self, seen: Vec3) -> Vec3 {
        self.right * seen.x + self.up * seen.y + self.towards * seen.z
    }

    pub fn project(&self, point: Vec3) -> Vec3 {
        Vec3::new(
            point.dot(self.right),
            point.dot(self.up),
            point.dot(self.towards),
        )
    }
}

/// The point's weights for the triangle's corners, seen from the camera, or
/// `None` if the point is outside it or the triangle is edge-on.
pub fn barycentric(point: Vec2, [a, b, c]: [Vec3; 3]) -> Option<Vec3> {
    let (a, b, c) = (a.truncate(), b.truncate(), c.truncate());
    let area = (b - a).perp_dot(c - a);
    if area.abs() < f32::EPSILON {
        return None;
    }
    let weight_b = (point - a).perp_dot(c - a) / area;
    let weight_c = (b - a).perp_dot(point - a) / area;
    let weights = Vec3::new(1.0 - weight_b - weight_c, weight_b, weight_c);
    (weights.min_element() >= 0.0).then_some(weights)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_are_none_outside_the_triangle() {
        let triangle = [Vec3::ZERO, Vec3::X, Vec3::Y];
        let inside = barycentric(Vec2::new(0.25, 0.25), triangle).unwrap();
        assert!((inside - Vec3::new(0.5, 0.25, 0.25)).length() < 1e-6);
        assert!(barycentric(Vec2::new(1.0, 1.0), triangle).is_none());
    }
}
