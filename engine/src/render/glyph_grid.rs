use glam::{DVec2, IVec2, UVec2, Vec3};

use super::page::{PageLayout, Placement};
use super::targets::{ALIGNMENT, EDGE};
use crate::scene::{Camera, Projection, View};

/// Where the character grid of still scenery lies. While the camera pans, the grid is
/// pinned to a point in the world, so glyphs move with what they show. When the camera
/// turns, it is pinned to what the camera looks at, which is the one point that stays in
/// place on the screen.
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

/// What the page shows, and where that is in the picture.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GridView {
    pub camera: Camera,
    /// Everything on the page, also what is on its shelf.
    pub view: View,
    /// The world's part of the page.
    pub world_view: View,
    /// A corner of the grid on the page.
    pub origin: IVec2,
    pub placement: Placement,
    /// The screen's top left corner in the picture.
    pub corner: IVec2,
}

impl GlyphGrid {
    /// The camera's view of the screen, on the same pixels as the last frame's grid.
    pub fn screen_view(&self, camera: &Camera, size: [u32; 2]) -> View {
        camera.pinned_view(size, self.pin.point)
    }

    /// What the page shows of the world, with the grid on whole pixels.
    pub fn view(&mut self, camera: &Camera, page: &PageLayout) -> GridView {
        let full_size = camera.unmagnified();
        let angles = [camera.yaw, camera.pitch];
        let projection = full_size.projection;
        if let Some(last) = self.last
            && (last.angles, last.projection) != (angles, projection)
        {
            self.pin = last.focus;
        }
        let world_view =
            full_size.view_with_edge(page.screen, page.margin, self.pin.point);
        let view = world_view.extended_below(page.shelf);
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
        let (placement, shift) = self.placement(camera, &world_view, page.screen);
        GridView {
            camera: full_size,
            view,
            world_view,
            origin,
            placement,
            corner: shift + EDGE as i32,
        }
    }

    /// Where the page is in the picture, and how far that was moved so that the grid
    /// starts at a multiple of `ALIGNMENT`.
    fn placement(
        &self,
        camera: &Camera,
        page: &View,
        screen: [u32; 2],
    ) -> (Placement, IVec2) {
        let picture = camera.view_with_edge(screen, [EDGE; 2], self.pin.point);
        let magnification = camera.magnification();
        let [page_size, picture_size] = [page.size, picture.size].map(UVec2::from);
        let placed = |on_page, in_picture| Placement {
            on_page,
            in_picture,
            picture_size: picture_size.as_vec2(),
            magnification,
            padding: 0.0,
        };
        if !picture.orthographic {
            let middle = |size: UVec2| size.as_vec2() / 2.0;
            return (placed(middle(page_size), middle(picture_size)), IVec2::ZERO);
        }
        // The pin is on a whole pixel of both, so a still world lands on the same parts
        // of pixels wherever the camera goes.
        let magnified = |pixels: IVec2| pixels.as_dvec2() * f64::from(magnification);
        let focus_in_picture = (picture_size / 2).as_ivec2();
        let pin_in_picture = focus_in_picture - picture.pixels_from_pin(camera.focus);
        let grid = pin_in_picture - magnified(self.pin.from_grid).round().as_ivec2();
        let shift = to_multiple(grid, ALIGNMENT as i32);
        let from_pin = magnified(page.pixels_from_pin(camera.focus));
        let focus: DVec2 = (pin_in_picture + shift).as_dvec2() + from_pin;
        let on_page = (page_size / 2).as_vec2();
        (placed(on_page, focus.as_vec2()), shift)
    }
}

/// The smallest step onto a multiple of `size`, at most half of it either way.
fn to_multiple(at: IVec2, size: i32) -> IVec2 {
    let half = IVec2::splat(size / 2);
    half - (at + half).rem_euclid(IVec2::splat(size))
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;

    const SIZE: [u32; 2] = [1280, 721];

    fn camera(focus: Vec3) -> Camera {
        Camera {
            focus,
            ..Camera::default()
        }
    }

    fn zoomed(camera: Camera, pixels_per_metre: f32) -> Camera {
        Camera {
            projection: Projection::Orthographic { pixels_per_metre },
            ..camera
        }
    }

    fn seen(grid: &mut GlyphGrid, camera: &Camera) -> GridView {
        grid.view(camera, &PageLayout::new(SIZE, camera.magnification()))
    }

    /// Where a point of the page is on the screen.
    fn on_screen(seen: &GridView, page: Vec2) -> Vec2 {
        let Placement {
            on_page,
            in_picture,
            magnification,
            ..
        } = seen.placement;
        in_picture + (page - on_page) * magnification - seen.corner.as_vec2()
    }

    /// Where the grid starts on the screen.
    fn origin(grid: &mut GlyphGrid, camera: &Camera) -> IVec2 {
        let seen = seen(grid, camera);
        on_screen(&seen, seen.origin.as_vec2()).round().as_ivec2()
    }

    #[test]
    fn a_turn_leaves_the_grid_where_it_is() {
        let mut grid = GlyphGrid::default();
        let mut camera = camera(Vec3::new(14.0, -9.0, 0.4));
        let before = origin(&mut grid, &camera);
        for _ in 0..50 {
            camera.yaw += 0.03;
            assert_eq!(origin(&mut grid, &camera), before);
        }
    }

    #[test]
    fn a_zoom_changes_nothing_on_the_page() {
        let mut grid = GlyphGrid::default();
        let camera = camera(Vec3::new(14.0, -9.0, 0.4));
        let before = seen(&mut grid, &camera);
        for zoom in [48.0, 61.3, 91.0, 160.0] {
            let after = seen(&mut grid, &zoomed(camera, zoom));
            assert_eq!((after.view, after.origin), (before.view, before.origin));
        }
    }

    #[test]
    fn the_page_lands_where_the_camera_sees_it() {
        let stone = Vec3::new(2.0, 2.5, 0.3);
        let near = camera(Vec3::new(3.0, 1.0, 0.0));
        let perspective = Camera {
            projection: Projection::Perspective {
                field_of_view: 0.6,
                distance: 15.0,
            },
            ..near
        };
        for camera in [near, zoomed(near, 48.0), zoomed(near, 160.0), perspective] {
            let seen = seen(&mut GlyphGrid::default(), &camera);
            let shown = on_screen(&seen, seen.view.to_pixels(stone));
            let wanted = camera.view(SIZE).to_pixels(stone);
            // A pixel of the page is up to two and a half of the screen.
            assert!((shown - wanted).length() < 2.6, "{shown} {wanted}");
        }
    }

    #[test]
    fn a_panned_world_moves_by_whole_pixels_at_every_zoom() {
        let stone = Vec3::new(2.0, 2.5, 0.3);
        for zoom in [48.0, 61.3, 64.0, 160.0] {
            let mut grid = GlyphGrid::default();
            let mut place = |step: f32| {
                let focus = Vec3::new(3.0 + 0.137 * step, 1.0, 0.0);
                let seen = seen(&mut grid, &zoomed(camera(focus), zoom));
                on_screen(&seen, seen.view.to_pixels(stone).round())
            };
            let before = place(0.0);
            for step in 1..50 {
                let moved = place(step as f32) - before;
                assert!((moved - moved.round()).length() < 0.01, "{zoom} {moved}");
            }
        }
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
            let seen = seen(&mut grid, &camera);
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
            let seen = seen(&mut grid, &camera(Vec3::X * 0.31 * step as f32));
            let on_screen = on_screen(&seen, seen.origin.as_vec2());
            let in_picture = on_screen.as_ivec2() + seen.corner;
            assert_eq!(in_picture.rem_euclid(IVec2::splat(16)), IVec2::ZERO);
            assert!((seen.corner - EDGE as i32).abs().max_element() <= 8);
        }
    }
}
