use bytemuck::{Pod, Zeroable};
use glam::{IVec2, Vec2, ivec2};

use super::gpu::Gpu;
use super::targets::{DEPTH_FORMAT, EDGE, SURFACE_FORMATS, texture, view};
use crate::ui::Rect;

/// The page reaches as far as a screen that shows glyphs this small. It has few steps,
/// because a page of another size has to be made anew, and its shadows change a little.
const REACHES: [f32; 2] = [0.75, 0.5];
/// What every graphics card can do.
const LONGEST_SIDE: u32 = 8192;
/// Keeps the glyphs of one portrait out of the next one.
const SHELF_GAP: i32 = 32;
const SHELF_STEP: u32 = 64;

/// Glyphs are made on a page that does not know of the zoom, so zooming cannot change
/// them. It shows more of the world than the screen does. Portraits stand on a shelf
/// below the world, where no part of it can be on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PageLayout {
    pub screen: [u32; 2],
    /// Pixels beyond the screen's left and right, and beyond its top and bottom.
    pub margin: [u32; 2],
    pub shelf: u32,
}

impl PageLayout {
    pub fn new(screen: [u32; 2], magnification: f32) -> Self {
        let [.., farthest] = REACHES;
        let reach = REACHES.into_iter().find(|&reach| reach <= magnification);
        let reach = reach.unwrap_or(farthest);
        let margin = screen.map(|side| {
            let beyond = side as f32 * (1.0 / reach - 1.0) / 2.0;
            let most = LONGEST_SIDE.saturating_sub(side) / 2;
            (beyond.ceil() as u32 + EDGE).min(most)
        });
        Self {
            screen,
            margin,
            shelf: 0,
        }
    }

    pub fn world_size(&self) -> [u32; 2] {
        let [width, height] = self.screen;
        let [across, down] = self.margin;
        [width + 2 * across, height + 2 * down]
    }

    pub fn size(&self) -> [u32; 2] {
        let [width, height] = self.world_size();
        [width, height + self.shelf]
    }

    /// The same page with room for things of these sizes, and where each one goes.
    pub fn with_shelf(self, sizes: impl Iterator<Item = IVec2>) -> (Self, Vec<Rect>) {
        let [width, top] = self.world_size().map(|side| side as i32);
        let mut corner = ivec2(0, top);
        let mut bottom = top;
        let places: Vec<Rect> = sizes
            .map(|size| {
                if corner.x > 0 && corner.x + size.x > width {
                    corner = ivec2(0, bottom + SHELF_GAP);
                }
                let place = Rect::at(corner, size);
                corner.x += size.x + SHELF_GAP;
                bottom = bottom.max(place.high.y);
                place
            })
            .collect();
        let shelf = ((bottom - top) as u32).next_multiple_of(SHELF_STEP);
        (Self { shelf, ..self }, places)
    }
}

/// Where a part of the page shows up in the picture. As in `shaders/placement.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct Placement {
    /// A point of the page.
    pub on_page: Vec2,
    /// The same point in the picture.
    pub in_picture: Vec2,
    pub picture_size: Vec2,
    pub magnification: f32,
    pub padding: f32,
}

/// The textures of the hidden render.
pub(crate) struct Page {
    pub layout: PageLayout,
    /// Item, colour, normal and uv.
    pub surfaces: [wgpu::TextureView; 4],
    pub depth: wgpu::TextureView,
    /// The same texture without its stencil, for shaders.
    pub depth_only: wgpu::TextureView,
}

impl Page {
    pub fn new(gpu: &Gpu, layout: PageLayout) -> Self {
        let size = layout.size();
        let depth = texture(gpu, "depth", DEPTH_FORMAT, size);
        Self {
            layout,
            surfaces: SURFACE_FORMATS
                .map(|format| view(&texture(gpu, "surfaces", format, size))),
            depth: view(&depth),
            depth_only: depth.create_view(&wgpu::TextureViewDescriptor {
                aspect: wgpu::TextureAspect::DepthOnly,
                ..Default::default()
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: [u32; 2] = [1280, 721];

    #[test]
    fn a_page_shows_all_that_the_screen_does() {
        for magnification in [0.5, 0.6, 0.75, 1.0, 2.5] {
            let page = PageLayout::new(SCREEN, magnification);
            let wider_than = |side: usize| SCREEN[side] as f32 / magnification;
            let [width, height] = page.world_size().map(|side| side as f32);
            assert!(width >= wider_than(0) && height >= wider_than(1));
        }
    }

    #[test]
    fn portraits_stand_below_the_world_without_touching() {
        let page = PageLayout::new(SCREEN, 1.0);
        let sizes = [ivec2(900, 200), ivec2(900, 300), ivec2(100, 50)];
        let (page, places) = page.with_shelf(sizes.into_iter());
        let [width, height] = page.size().map(|side| side as i32);
        let below = Rect {
            low: ivec2(0, page.world_size()[1] as i32),
            high: ivec2(width, height),
        };
        let is_inside = |place: &Rect| place.overlap(&below) == *place;
        assert!(places.iter().all(is_inside), "{places:?}");
        assert!(places[0].overlap(&places[1]).is_empty());
        assert!(places[1].overlap(&places[2]).is_empty());
        assert!(places[0].overlap(&places[2]).is_empty());
    }
}
