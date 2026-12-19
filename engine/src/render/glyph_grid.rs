use glam::{IVec2, Vec2, Vec3};

use crate::scene::{Camera, Projection, View};

/// Where the character grid of still scenery lies. While the camera pans, the grid is
/// pinned to a point in the world, so glyphs move with what they show. When the camera
/// turns or zooms, it is pinned to what the camera looks at, which is the one point that
/// stays in place on the screen.
#[derive(Default)]
pub(crate) struct GlyphGrid {
    pin: Pin,
    last: Option<Seen>,
}

/// A point in the world, and how many pixels it is from a corner of the grid.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pin {
    point: Vec3,
    from_grid: IVec2,
}

/// What a frame looked like.
#[derive(Clone, Copy, PartialEq)]
struct Seen {
    angles: [f32; 2],
    projection: Projection,
    focus: Pin,
}

/// A view in which a corner of the grid lies on a given pixel.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GridView {
    pub camera: Camera,
    pub view: View,
    pub origin: IVec2,
    /// How far the picture was moved to line up with the targets.
    pub shift: Vec2,
}

impl GlyphGrid {
    /// The camera's view of the screen, on the same pixels as the last frame's grid.
    pub fn screen_view(&self, camera: &Camera, size: [u32; 2]) -> View {
        camera.pinned_view(size, self.pin.point)
    }

    /// The camera's view with `edge` more pixels on every side, moved so that the grid
    /// starts at a multiple of `alignment` pixels.
    pub fn view(
        &mut self,
        camera: &Camera,
        size: [u32; 2],
        edge: u32,
        alignment: u32,
    ) -> GridView {
        let angles = [camera.yaw, camera.pitch];
        let projection = camera.projection;
        if let Some(last) = self.last
            && (last.angles, last.projection) != (angles, projection)
        {
            self.pin = last.focus;
        }
        let view = camera.view_with_edge(size, edge, self.pin.point);
        let pixel_of = |point| view.to_pixels(point).round().as_ivec2();
        let origin = pixel_of(self.pin.point) - self.pin.from_grid;
        let focus = view.snapped(camera.focus);
        self.last = Some(Seen {
            angles,
            projection,
            focus: Pin {
                point: focus,
                from_grid: pixel_of(focus) - origin,
            },
        });
        let shift = match camera.projection {
            Projection::Orthographic { .. } => to_multiple(origin, alignment as i32),
            Projection::Perspective { .. } => IVec2::ZERO,
        };
        GridView {
            camera: *camera,
            view: view.shifted(shift.as_vec2()),
            origin: origin + shift,
            shift: shift.as_vec2(),
        }
    }
}

/// The smallest step onto a multiple of `size`, at most half of it either way.
fn to_multiple(at: IVec2, size: i32) -> IVec2 {
    let half = IVec2::splat(size / 2);
    half - (at + half).rem_euclid(IVec2::splat(size))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [u32; 2] = [1280, 721];

    fn camera(focus: Vec3) -> Camera {
        Camera {
            focus,
            ..Camera::default()
        }
    }

    /// Where the grid starts on the visible screen.
    fn origin(grid: &mut GlyphGrid, camera: &Camera) -> IVec2 {
        let seen = grid.view(camera, SIZE, 20, 16);
        seen.origin - seen.shift.as_ivec2()
    }

    #[test]
    fn a_turn_or_a_zoom_leaves_the_grid_where_it_is() {
        let mut grid = GlyphGrid::default();
        let mut camera = camera(Vec3::new(14.0, -9.0, 0.4));
        let before = origin(&mut grid, &camera);
        for _ in 0..50 {
            camera.yaw += 0.03;
            assert_eq!(origin(&mut grid, &camera), before);
        }
        camera.projection = Projection::Orthographic {
            pixels_per_metre: 91.0,
        };
        assert_eq!(origin(&mut grid, &camera), before);
    }

    #[test]
    fn the_grid_moves_with_the_world_while_the_camera_pans() {
        let mut grid = GlyphGrid::default();
        let mut camera = camera(Vec3::new(3.0, 1.0, 0.0));
        origin(&mut grid, &camera);
        camera.yaw += 0.4;
        let stone = Vec3::new(2.0, 2.5, 0.3);
        let mut from_grid = |focus: Vec3| {
            camera.focus = focus;
            let seen = grid.view(&camera, SIZE, 20, 16);
            seen.view.to_pixels(stone) - seen.origin.as_vec2()
        };
        let before = from_grid(Vec3::new(3.0, 1.0, 0.0));
        for step in 1..50 {
            let focus = Vec3::new(3.0 + 0.137 * step as f32, 1.0, 0.0);
            assert!((from_grid(focus) - before).length() < 0.02);
        }
    }

    #[test]
    fn grids_start_on_a_multiple_of_the_alignment() {
        let mut grid = GlyphGrid::default();
        for step in 0..20 {
            let seen = grid.view(&camera(Vec3::X * 0.31 * step as f32), SIZE, 20, 16);
            assert_eq!(seen.origin.rem_euclid(IVec2::splat(16)), IVec2::ZERO);
            assert!(seen.shift.abs().max_element() <= 8.0);
        }
    }
}
