use glam::camera::rh::proj::directx;
use glam::{Mat4, Vec2};

const DEPTH_RANGE: f32 = 1000.0;
const DEFAULT_PIXELS_PER_UNIT: f32 = 32.0;

/// An orthographic 2D camera. One world unit is one character tall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub centre: Vec2,
    pub pixels_per_unit: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            centre: Vec2::ZERO,
            pixels_per_unit: DEFAULT_PIXELS_PER_UNIT,
        }
    }
}

impl Camera {
    /// Higher z is closer to the camera, so it draws on top.
    pub(crate) fn view_projection(&self, width: u32, height: u32) -> Mat4 {
        let half_size =
            Vec2::new(width as f32, height as f32) / self.pixels_per_unit / 2.0;
        let bottom_left = self.centre - half_size;
        let top_right = self.centre + half_size;
        directx::orthographic(
            bottom_left.x,
            top_right.x,
            bottom_left.y,
            top_right.y,
            -DEPTH_RANGE,
            DEPTH_RANGE,
        )
    }

    /// Converts a window position in pixels (origin top left, y down) to world
    /// units.
    pub fn screen_to_world(&self, pixel: Vec2, [width, height]: [u32; 2]) -> Vec2 {
        let from_middle = pixel - Vec2::new(width as f32, height as f32) / 2.0;
        self.centre + Vec2::new(from_middle.x, -from_middle.y) / self.pixels_per_unit
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    #[test]
    fn higher_z_is_closer_to_the_camera() {
        let matrix = Camera::default().view_projection(800, 600);
        let near = matrix.project_point3(Vec3::new(0.0, 0.0, 5.0));
        let far = matrix.project_point3(Vec3::new(0.0, 0.0, -5.0));
        assert!(near.z < far.z);
    }

    #[test]
    fn centre_maps_to_the_middle_of_the_screen() {
        let camera = Camera {
            centre: Vec2::new(3.0, -2.0),
            pixels_per_unit: 10.0,
        };
        let point = camera
            .view_projection(800, 600)
            .project_point3(Vec3::new(3.0, -2.0, 0.0));
        assert!(point.truncate().length() < 1e-6);
    }

    #[test]
    fn screen_to_world_matches_the_projection() {
        let camera = Camera {
            centre: Vec2::new(3.0, -2.0),
            pixels_per_unit: 10.0,
        };
        let world = camera.screen_to_world(Vec2::new(600.0, 100.0), [800, 600]);
        assert_eq!(world, Vec2::new(23.0, 18.0));
        let clip = camera
            .view_projection(800, 600)
            .project_point3(world.extend(0.0));
        assert!((clip.truncate() - Vec2::new(0.5, 2.0 / 3.0)).length() < 1e-6);
    }
}
