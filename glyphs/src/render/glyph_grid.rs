use glam::{IVec2, Vec2, Vec3};

use super::targets::{ALIGNMENT, EDGE};
use crate::scene::{GlyphCamera, GlyphProjection, View};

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
    projection: GlyphProjection,
    focus: Pin,
}

/// What one frame sees, with a corner of the grid on a given pixel.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GridView {
    pub camera: GlyphCamera,
    /// Of the screen, without the edges that the picture has.
    pub screen: View,
    /// Of the whole picture.
    pub view: View,
    /// Where the grid starts in the picture.
    pub origin: IVec2,
    /// The screen's top left corner in the picture.
    pub corner: Vec2,
}

impl GlyphGrid {
    /// The camera's view with `EDGE` more pixels on every side, moved so that the grid
    /// starts at a multiple of `ALIGNMENT` pixels.
    pub fn view(&mut self, camera: &GlyphCamera, size: [u32; 2]) -> GridView {
        let angles = [camera.yaw, camera.pitch];
        let projection = camera.projection;
        if let Some(last) = self.last
            && (last.angles, last.projection) != (angles, projection)
        {
            self.pin = last.focus;
        }
        let view = camera.view_with_edge(size, EDGE, self.pin.point);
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
            GlyphProjection::Orthographic { .. } => {
                to_multiple(origin, ALIGNMENT as i32)
            }
            GlyphProjection::Perspective { .. } => IVec2::ZERO,
        };
        GridView {
            camera: *camera,
            screen: camera.pinned_view(size, self.pin.point),
            view: view.shifted(shift.as_vec2()),
            origin: origin + shift,
            corner: shift.as_vec2() + EDGE as f32,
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

    fn camera(focus: Vec3) -> GlyphCamera {
        GlyphCamera {
            focus,
            ..GlyphCamera::default()
        }
    }

    /// Where the grid starts on the visible screen.
    fn origin(grid: &mut GlyphGrid, camera: &GlyphCamera) -> IVec2 {
        let seen = grid.view(camera, SIZE);
        seen.origin - seen.corner.as_ivec2()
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
        camera.projection = GlyphProjection::Orthographic {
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
            let seen = grid.view(&camera, SIZE);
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
            let seen = grid.view(&camera(Vec3::X * 0.31 * step as f32), SIZE);
            let alignment = IVec2::splat(ALIGNMENT as i32);
            assert_eq!(seen.origin.rem_euclid(alignment), IVec2::ZERO);
            let shift = seen.corner - EDGE as f32;
            assert!(shift.abs().max_element() <= 8.0);
        }
    }

    #[test]
    fn the_screen_shows_the_same_pixels_as_the_picture() {
        let mut grid = GlyphGrid::default();
        let stone = Vec3::new(2.0, 2.5, 0.3);
        for step in 0..20 {
            let seen = grid.view(&camera(Vec3::X * 0.31 * step as f32), SIZE);
            let in_picture = seen.view.to_pixels(stone) - seen.corner;
            let moved = seen.screen.to_pixels(stone) - in_picture;
            assert!(moved.length() < 0.02, "{moved}");
        }
    }
}
