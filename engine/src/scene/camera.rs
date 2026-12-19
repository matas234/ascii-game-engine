use std::f32::consts::{FRAC_PI_4, PI, TAU};

use glam::camera::rh::{proj, view};
use glam::{DVec3, IVec2, Mat4, Vec2, Vec3, dvec2};

/// Looks at `focus` from above. Angles are in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The point in the middle of the screen.
    pub focus: Vec3,
    /// Which way the camera looks along the ground, anticlockwise from +x.
    pub yaw: f32,
    /// How far the camera looks down. A quarter turn looks straight down.
    pub pitch: f32,
    pub projection: Projection,
    /// Pixels to a metre at which glyphs have the size that their material gives them.
    /// An orthographic camera magnifies them from there, and they stay the same ones.
    pub full_size_zoom: f32,
}

const DEFAULT_ZOOM: f32 = 64.0;
/// Glyphs cannot be read when they are smaller than this. Zoomed out further there are
/// fewer of them, because a picture of the whole world would not fit in memory.
const LEAST_MAGNIFICATION: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Projection {
    /// No perspective. A still world scrolls without any shimmer.
    Orthographic { pixels_per_metre: f32 },
    /// `distance` is from the camera to its focus, in metres.
    Perspective { field_of_view: f32, distance: f32 },
}

/// Directions of the screen in the world, unit length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewAxes {
    pub right: Vec3,
    pub up: Vec3,
    /// Into the screen.
    pub forward: Vec3,
}

/// A camera fixed to a screen size and snapped to its pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Takes local points, which count from `origin`.
    pub(crate) projection: Mat4,
    /// Whole metres near the focus. Far out in the world, `f32` is too coarse to
    /// multiply places by the projection.
    pub(crate) origin: Vec3,
    pub axes: ViewAxes,
    /// The camera's position. Far behind the scene when orthographic.
    pub eye: Vec3,
    pub size: [u32; 2],
    pub orthographic: bool,
    /// Pixels to a metre at the camera's focus.
    pub pixels_per_metre: f32,
    /// A point that lies on a pixel's corner. Others are snapped by whole pixels from it.
    pin: Vec3,
}

// How far an orthographic camera sees in front of and behind its focus.
const DEPTH_REACH: f32 = 150.0;
const NEAR_PLANE: f32 = 0.2;

impl Default for Camera {
    fn default() -> Self {
        Self {
            focus: Vec3::ZERO,
            yaw: FRAC_PI_4,
            pitch: 35_f32.to_radians(),
            projection: Projection::Orthographic {
                pixels_per_metre: DEFAULT_ZOOM,
            },
            full_size_zoom: DEFAULT_ZOOM,
        }
    }
}

impl Projection {
    /// There is nothing between two kinds of projection, so that changes at once.
    fn gliding_to(self, goal: Self, amount: f32) -> Self {
        use Projection::{Orthographic, Perspective};
        match (self, goal) {
            (
                Orthographic {
                    pixels_per_metre: from,
                },
                Orthographic {
                    pixels_per_metre: to,
                },
            ) => Orthographic {
                pixels_per_metre: mix(from, to, amount),
            },
            (
                Perspective {
                    field_of_view: from,
                    distance: near,
                },
                Perspective {
                    field_of_view: to,
                    distance: far,
                },
            ) => Perspective {
                field_of_view: mix(from, to, amount),
                distance: mix(near, far, amount),
            },
            (Orthographic { .. }, Perspective { .. })
            | (Perspective { .. }, Orthographic { .. }) => goal,
        }
    }
}

fn mix(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

impl Camera {
    pub fn axes(&self) -> ViewAxes {
        let (yaw_sine, yaw_cosine) = self.yaw.sin_cos();
        let (pitch_sine, pitch_cosine) = self.pitch.sin_cos();
        let along_ground = Vec3::new(yaw_cosine, yaw_sine, 0.0);
        let right = Vec3::new(yaw_sine, -yaw_cosine, 0.0);
        let forward = along_ground * pitch_cosine - Vec3::Z * pitch_sine;
        ViewAxes {
            right,
            up: right.cross(forward),
            forward,
        }
    }

    /// A camera `amount` of the way to another one. It turns the shorter way around.
    pub(crate) fn gliding_to(&self, goal: &Self, amount: f32) -> Self {
        if amount >= 1.0 {
            return *goal;
        }
        let turn = (goal.yaw - self.yaw + PI).rem_euclid(TAU) - PI;
        Self {
            // Written so that a still camera does not move by a rounding error.
            focus: self.focus + (goal.focus - self.focus) * amount,
            yaw: self.yaw + turn * amount,
            pitch: mix(self.pitch, goal.pitch, amount),
            projection: self.projection.gliding_to(goal.projection, amount),
            full_size_zoom: goal.full_size_zoom,
        }
    }

    /// How many times larger than usual the screen shows glyphs.
    pub(crate) fn magnification(&self) -> f32 {
        match self.projection {
            Projection::Orthographic { pixels_per_metre } => {
                let usual = self.full_size_zoom.max(1.0);
                (pixels_per_metre / usual).max(LEAST_MAGNIFICATION)
            }
            Projection::Perspective { .. } => 1.0,
        }
    }

    /// The camera that glyphs are made for. It is the same at every zoom.
    pub(crate) fn unmagnified(&self) -> Self {
        let projection = match self.projection {
            Projection::Orthographic { pixels_per_metre } => Projection::Orthographic {
                pixels_per_metre: (pixels_per_metre / LEAST_MAGNIFICATION)
                    .min(self.full_size_zoom.max(1.0)),
            },
            perspective @ Projection::Perspective { .. } => perspective,
        };
        Self {
            projection,
            ..*self
        }
    }

    pub fn view(&self, size: [u32; 2]) -> View {
        self.pinned_view(size, Vec3::ZERO)
    }

    pub(crate) fn pinned_view(&self, size: [u32; 2], pin: Vec3) -> View {
        match self.projection {
            Projection::Orthographic { pixels_per_metre } => {
                self.orthographic_view(size, pixels_per_metre, pin)
            }
            Projection::Perspective {
                field_of_view,
                distance,
            } => self.perspective_view(size, field_of_view, distance),
        }
    }

    /// The same view with more pixels on every side and `pin` on a pixel's corner. `edge`
    /// is for the left and right, then for the top and bottom.
    pub(crate) fn view_with_edge(
        &self,
        size: [u32; 2],
        edge: [u32; 2],
        pin: Vec3,
    ) -> View {
        let larger = [size[0] + 2 * edge[0], size[1] + 2 * edge[1]];
        let widened = match self.projection {
            Projection::Orthographic { .. } => self.projection,
            Projection::Perspective {
                field_of_view,
                distance,
            } => {
                let growth = larger[1] as f32 / size[1].max(1) as f32;
                let tangent = (field_of_view / 2.0).tan() * growth;
                Projection::Perspective {
                    field_of_view: 2.0 * tangent.atan(),
                    distance,
                }
            }
        };
        let camera = Self {
            projection: widened,
            ..*self
        };
        camera.pinned_view(larger, pin)
    }

    fn orthographic_view(
        &self,
        size: [u32; 2],
        pixels_per_metre: f32,
        pin: Vec3,
    ) -> View {
        let axes = self.axes();
        let origin = self.focus.round();
        let pixels = Pixels {
            axes,
            per_metre: pixels_per_metre,
            from_pin: origin.as_dvec3() - pin.as_dvec3(),
        };
        let focus = pixels.snapped(self.focus - origin);
        let eye = focus - axes.forward * DEPTH_REACH;
        // An odd size would put the focus between two pixels, so the halves are
        // rounded apart to keep the pin on a pixel's corner.
        let [left, top] = size.map(|side| (side / 2) as f32 / pixels_per_metre);
        let [right, bottom] =
            size.map(|side| side.div_ceil(2) as f32 / pixels_per_metre);
        let depth = 2.0 * DEPTH_REACH;
        let lens = proj::directx::orthographic(-left, right, -bottom, top, 0.0, depth);
        View {
            projection: lens * view::look_to_mat4(eye, axes.forward, axes.up),
            origin,
            axes,
            eye: eye + origin,
            size,
            orthographic: true,
            pixels_per_metre,
            pin,
        }
    }

    fn perspective_view(
        &self,
        size: [u32; 2],
        field_of_view: f32,
        distance: f32,
    ) -> View {
        let axes = self.axes();
        let origin = self.focus.round();
        let eye = self.focus - origin - axes.forward * distance;
        let [width, height] = size.map(|side| side.max(1) as f32);
        let far = distance + 2.0 * DEPTH_REACH;
        let lens =
            proj::directx::perspective(field_of_view, width / height, NEAR_PLANE, far);
        let height_at_focus = 2.0 * distance * (field_of_view / 2.0).tan();
        View {
            projection: lens * view::look_to_mat4(eye, axes.forward, axes.up),
            origin,
            axes,
            eye: eye + origin,
            size,
            orthographic: false,
            pixels_per_metre: height / height_at_focus,
            pin: Vec3::ZERO,
        }
    }
}

/// The pixels of an orthographic view, laid out in the world.
struct Pixels {
    axes: ViewAxes,
    per_metre: f32,
    /// The way from a point on a pixel's corner to the origin of local points.
    from_pin: DVec3,
}

impl Pixels {
    /// Moves a local point by less than a pixel so it lands on a pixel's corner.
    fn snapped(&self, local: Vec3) -> Vec3 {
        let per_metre = f64::from(self.per_metre);
        let from_pin = self.from_pin + local.as_dvec3();
        let correction = |axis: Vec3| {
            let pixels = from_pin.dot(axis.as_dvec3()) * per_metre;
            axis * ((pixels.round() - pixels) / per_metre) as f32
        };
        local + correction(self.axes.right) + correction(self.axes.up)
    }

    /// Whole pixels right and down from the pin to a local point once it is snapped.
    fn count_from_pin(&self, local: Vec3) -> IVec2 {
        let from_pin = self.from_pin + local.as_dvec3();
        let along = |axis: Vec3| {
            (from_pin.dot(axis.as_dvec3()) * f64::from(self.per_metre)).round()
        };
        dvec2(along(self.axes.right), -along(self.axes.up)).as_ivec2()
    }
}

impl View {
    /// The point counted from `origin`.
    pub(crate) fn local(&self, point: Vec3) -> Vec3 {
        point - self.origin
    }

    /// Where a point lands on screen, in pixels from the top left.
    pub fn to_pixels(&self, point: Vec3) -> Vec2 {
        self.local_to_pixels(self.local(point))
    }

    pub(crate) fn local_to_pixels(&self, local: Vec3) -> Vec2 {
        let clip = self.projection.project_point3(local).truncate();
        let size = Vec2::new(self.size[0] as f32, self.size[1] as f32);
        (clip * Vec2::new(0.5, -0.5) + 0.5) * size
    }

    /// The local point under a pixel that is as deep in the picture as another one.
    pub(crate) fn local_under(&self, pixel: Vec2, beside: Vec3) -> Vec3 {
        let size = Vec2::new(self.size[0] as f32, self.size[1] as f32);
        let clip = (pixel / size * 2.0 - 1.0) * Vec2::new(1.0, -1.0);
        let depth = self.projection.project_point3(beside).z;
        let unproject = self.projection.inverse();
        unproject.project_point3(clip.extend(depth))
    }

    /// The same view with more rows of pixels below it.
    pub(crate) fn extended_below(self, rows: u32) -> Self {
        let [width, height] = self.size;
        let size = [width, height + rows];
        let share = height as f32 / size[1] as f32;
        let squeezed = Mat4::from_translation(Vec3::Y * (1.0 - share))
            * Mat4::from_scale(Vec3::new(1.0, share, 1.0));
        Self {
            projection: squeezed * self.projection,
            size,
            ..self
        }
    }

    /// Moves a point by less than a pixel so that things which follow the camera
    /// or cross the screen rasterise the same way in every frame.
    pub fn snapped(&self, point: Vec3) -> Vec3 {
        self.local_snapped(self.local(point)) + self.origin
    }

    pub(crate) fn local_snapped(&self, local: Vec3) -> Vec3 {
        match self.orthographic {
            true => self.pixels().snapped(local),
            false => local,
        }
    }

    fn pixels(&self) -> Pixels {
        Pixels {
            axes: self.axes,
            per_metre: self.pixels_per_metre,
            from_pin: self.origin.as_dvec3() - self.pin.as_dvec3(),
        }
    }

    /// Whole pixels right and down from the pin to a point, when orthographic. Exact
    /// however far the pin is off the screen.
    pub(crate) fn pixels_from_pin(&self, point: Vec3) -> IVec2 {
        self.pixels().count_from_pin(self.local(point))
    }

    /// Whether a ball may be visible.
    pub fn sees(&self, centre: Vec3, radius: f32) -> bool {
        self.sees_local(self.local(centre), radius)
    }

    pub(crate) fn sees_local(&self, centre: Vec3, radius: f32) -> bool {
        let [width, height] = self.size.map(|side| side as f32);
        if !self.orthographic {
            return self.is_in_front(centre, radius);
        }
        let reach = radius * self.pixels_per_metre;
        let at = self.local_to_pixels(centre);
        at.x > -reach && at.y > -reach && at.x < width + reach && at.y < height + reach
    }

    fn is_in_front(&self, centre: Vec3, radius: f32) -> bool {
        (centre - self.local(self.eye)).dot(self.axes.forward) > -radius
    }

    /// The point under a pixel on the level plane at `height`, such as where the
    /// cursor touches the ground. `None` when the camera looks along the plane.
    pub fn ground_under(&self, pixel: Vec2, height: f32) -> Option<Vec3> {
        let size = Vec2::new(self.size[0] as f32, self.size[1] as f32);
        let clip = (pixel / size * 2.0 - 1.0) * Vec2::new(1.0, -1.0);
        let unproject = self.projection.inverse();
        let near = unproject.project_point3(clip.extend(0.0));
        let direction = unproject.project_point3(clip.extend(1.0)) - near;
        let is_level = direction.z.abs() < f32::EPSILON;
        let depth = (height - self.origin.z - near.z) / direction.z;
        (!is_level).then(|| near + direction * depth + self.origin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [u32; 2] = [1280, 721];

    #[test]
    fn an_edge_moves_the_picture_without_scaling_it() {
        let perspective = Camera {
            projection: Projection::Perspective {
                field_of_view: 0.8,
                distance: 12.0,
            },
            ..Camera::default()
        };
        let point = Vec3::new(1.0, 2.0, 0.5);
        for camera in [Camera::default(), perspective] {
            let inner = camera.view(SIZE).to_pixels(point);
            let outer = camera
                .view_with_edge(SIZE, [12; 2], Vec3::ZERO)
                .to_pixels(point);
            assert!((outer - inner - 12.0).length() < 0.01, "{inner} {outer}");
        }
    }

    #[test]
    fn a_gliding_camera_turns_the_shorter_way_around() {
        let start = Camera {
            yaw: 0.1,
            ..Camera::default()
        };
        let goal = Camera {
            yaw: TAU - 0.1,
            focus: Vec3::X,
            ..start
        };
        let middle = start.gliding_to(&goal, 0.5);
        assert!(middle.yaw.abs() < 1e-5, "{}", middle.yaw);
        assert_eq!(middle.focus, Vec3::X * 0.5);
        assert_eq!(start.gliding_to(&goal, 1.0), goal);
        assert_eq!(start.gliding_to(&start, 0.3), start);
    }

    #[test]
    fn the_default_camera_looks_north_east_and_down() {
        let axes = Camera::default().axes();
        assert!(axes.forward.x > 0.0 && axes.forward.y > 0.0);
        assert!(axes.forward.z < 0.0);
        assert!(axes.up.z > 0.0, "up on screen is up in the world");
        assert!(axes.right.z.abs() < 1e-6);
    }

    #[test]
    fn the_world_origin_stays_on_a_pixel_corner() {
        (0..50).for_each(|step| {
            let camera = Camera {
                focus: Vec3::new(0.013, -0.031, 0.007) * step as f32,
                ..Camera::default()
            };
            let at = camera.view(SIZE).to_pixels(Vec3::ZERO);
            assert!((at - at.round()).length() < 1e-2, "{at}");
        });
    }

    #[test]
    fn the_ground_under_a_point_is_that_point() {
        let view = Camera::default().view(SIZE);
        let point = Vec3::new(2.0, -3.0, 0.5);
        let found = view.ground_under(view.to_pixels(point), 0.5);
        assert!(found.is_some_and(|found| found.distance(point) < 1e-2));
    }

    #[test]
    fn perspective_keeps_the_focus_in_the_middle() {
        let camera = Camera {
            projection: Projection::Perspective {
                field_of_view: 0.5,
                distance: 20.0,
            },
            ..Camera::default()
        };
        let at = camera.view([800, 600]).to_pixels(Vec3::ZERO);
        assert!((at - Vec2::new(400.0, 300.0)).length() < 1e-2);
    }
}
