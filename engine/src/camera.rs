use glam::camera::rh::proj::directx;
use glam::{Mat4, Vec2, Vec3};

const DEPTH_RANGE: f32 = 1000.0;
const DEFAULT_PIXELS_PER_UNIT: f32 = 32.0;

/// An orthographic camera over the ground, the x-y plane. z is height, and one
/// world unit is one character tall.
///
/// With `pitch` at 0 the camera looks straight down, which is the 2D view: z
/// only decides what draws on top. A positive pitch tilts it to look north
/// from the south, so height shows as up on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The point on the ground at the middle of the screen.
    pub centre: Vec2,
    pub pixels_per_unit: f32,
    /// Radians from looking straight down.
    pub pitch: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            centre: Vec2::ZERO,
            pixels_per_unit: DEFAULT_PIXELS_PER_UNIT,
            pitch: 0.0,
        }
    }
}

impl Camera {
    /// Higher z is closer to the camera, so it draws on top.
    pub(crate) fn view_projection(&self, width: u32, height: u32) -> Mat4 {
        let half_size =
            Vec2::new(width as f32, height as f32) / self.pixels_per_unit / 2.0;
        let projection = directx::orthographic(
            -half_size.x,
            half_size.x,
            -half_size.y,
            half_size.y,
            -DEPTH_RANGE,
            DEPTH_RANGE,
        );
        let view = Mat4::from_rotation_x(-self.pitch)
            * Mat4::from_translation(-self.centre.extend(0.0));
        projection * view
    }

    /// The world directions of the screen's right and up, which glyphs are
    /// drawn along so they always face the camera.
    pub(crate) fn screen_axes(&self) -> (Vec3, Vec3) {
        let up = Vec3::new(0.0, self.pitch.cos(), self.pitch.sin());
        (Vec3::X, up)
    }

    /// The direction from the scene towards the camera.
    pub fn towards_camera(&self) -> Vec3 {
        Vec3::new(0.0, -self.pitch.sin(), self.pitch.cos())
    }

    /// Converts a window position in pixels (origin top left, y down) to the
    /// point on the ground under it, in world units.
    pub fn screen_to_world(&self, pixel: Vec2, [width, height]: [u32; 2]) -> Vec2 {
        let from_middle = pixel - Vec2::new(width as f32, height as f32) / 2.0;
        let (right, up) = self.screen_axes();
        let units = from_middle / self.pixels_per_unit;
        let on_screen = self.centre.extend(0.0) + right * units.x - up * units.y;
        let towards = self.towards_camera();
        (on_screen - towards * (on_screen.z / towards.z)).truncate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera(pitch: f32) -> Camera {
        Camera {
            centre: Vec2::new(3.0, -2.0),
            pixels_per_unit: 10.0,
            pitch,
        }
    }

    #[test]
    fn higher_z_is_closer_to_the_camera() {
        let matrix = Camera::default().view_projection(800, 600);
        let near = matrix.project_point3(Vec3::new(0.0, 0.0, 5.0));
        let far = matrix.project_point3(Vec3::new(0.0, 0.0, -5.0));
        assert!(near.z < far.z);
    }

    #[test]
    fn centre_maps_to_the_middle_of_the_screen() {
        for pitch in [0.0, 0.7] {
            let point = camera(pitch)
                .view_projection(800, 600)
                .project_point3(Vec3::new(3.0, -2.0, 0.0));
            assert!(point.truncate().length() < 1e-6, "{point}");
        }
    }

    #[test]
    fn screen_to_world_matches_the_projection() {
        let world = camera(0.0).screen_to_world(Vec2::new(600.0, 100.0), [800, 600]);
        assert_eq!(world, Vec2::new(23.0, 18.0));
        let clip = camera(0.0)
            .view_projection(800, 600)
            .project_point3(world.extend(0.0));
        assert!((clip.truncate() - Vec2::new(0.5, 2.0 / 3.0)).length() < 1e-6);
    }

    #[test]
    fn a_tilted_camera_finds_the_ground_under_the_pointer() {
        let camera = camera(0.7);
        let world = camera.screen_to_world(Vec2::new(600.0, 100.0), [800, 600]);
        let clip = camera
            .view_projection(800, 600)
            .project_point3(world.extend(0.0));
        assert!((clip.truncate() - Vec2::new(0.5, 2.0 / 3.0)).length() < 1e-5);
    }

    #[test]
    fn a_tilted_camera_shows_height_as_up() {
        let matrix = camera(0.7).view_projection(800, 600);
        let ground = matrix.project_point3(Vec3::new(3.0, -2.0, 0.0));
        let raised = matrix.project_point3(Vec3::new(3.0, -2.0, 1.0));
        assert!(raised.y > ground.y);
        assert!(raised.z < ground.z, "the raised point is closer");
        let (right, up) = camera(0.7).screen_axes();
        let towards = camera(0.7).towards_camera();
        assert!(right.dot(up).abs() < 1e-6 && up.dot(towards).abs() < 1e-6);
    }
}
