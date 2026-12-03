use std::collections::HashMap;

use glam::{IVec2, Vec2};

use crate::Scene;
use crate::world::occlusion::ViewAxes;

/// A rectangle of the screen plane in world units, x across and y up, as
/// `ViewAxes::project` places points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenArea {
    pub low: Vec2,
    pub high: Vec2,
}

impl ScreenArea {
    /// What the camera shows, grown by `margin` on every side so things just
    /// off the edge, such as a glyph's far half, still count.
    pub fn seen(scene: &Scene, margin: f32) -> Self {
        let camera = &scene.camera;
        let axes = ViewAxes::of(camera);
        let middle = axes.project(camera.centre.extend(0.0)).truncate();
        let [width, height] = scene.screen_size();
        let screen = Vec2::new(width as f32, height as f32);
        let half = screen / camera.pixels_per_unit / 2.0 + Vec2::splat(margin);
        Self {
            low: middle - half,
            high: middle + half,
        }
    }

    /// The whole plane.
    pub fn everywhere() -> Self {
        Self {
            low: Vec2::splat(f32::MIN),
            high: Vec2::splat(f32::MAX),
        }
    }

    pub fn contains(&self, point: Vec2) -> bool {
        point.cmpge(self.low).all() && point.cmple(self.high).all()
    }

    /// Whether any of the box from `low` to `high` is inside.
    pub fn overlaps(&self, low: Vec2, high: Vec2) -> bool {
        low.cmple(self.high).all() && high.cmpge(self.low).all()
    }
}

/// Things sorted into squares of the screen plane, so a frame finds what is
/// on screen without looking at the rest of the world.
pub struct Buckets<T> {
    size: f32,
    buckets: HashMap<IVec2, Vec<T>>,
    // The lowest and highest squares that hold anything.
    first: IVec2,
    last: IVec2,
}

impl<T> Buckets<T> {
    /// `seen` gives where each thing is on the screen plane, and `size` is
    /// the side of a square in world units.
    pub fn new(
        things: impl IntoIterator<Item = T>,
        seen: impl Fn(&T) -> Vec2,
        size: f32,
    ) -> Self {
        let mut buckets: HashMap<IVec2, Vec<T>> = HashMap::new();
        let (mut first, mut last) = (IVec2::MAX, IVec2::MIN);
        for thing in things {
            let square = (seen(&thing) / size).floor().as_ivec2();
            (first, last) = (first.min(square), last.max(square));
            buckets.entry(square).or_default().push(thing);
        }
        Self {
            size,
            buckets,
            first,
            last,
        }
    }

    /// Everything in the squares that touch `area`. Things in the squares at
    /// its edge may lie a little outside it.
    pub fn within(&self, area: ScreenArea) -> impl Iterator<Item = &T> {
        let first = (area.low / self.size).floor().as_ivec2().max(self.first);
        let last = (area.high / self.size).floor().as_ivec2().min(self.last);
        (first.y..=last.y)
            .flat_map(move |y| (first.x..=last.x).map(move |x| IVec2::new(x, y)))
            .filter_map(|square| self.buckets.get(&square))
            .flatten()
    }

    pub fn len(&self) -> usize {
        self.buckets.values().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.buckets.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_things_near_the_area_are_found() {
        let points = (0..100).map(|step| Vec2::new(step as f32, 0.0));
        let buckets = Buckets::new(points, |point| *point, 4.0);
        let area = ScreenArea {
            low: Vec2::new(10.0, -1.0),
            high: Vec2::new(20.0, 1.0),
        };
        let found: Vec<f32> = buckets.within(area).map(|point| point.x).collect();
        assert!(found.iter().all(|&x| (8.0..24.0).contains(&x)), "{found:?}");
        assert!((10..=20).all(|x| found.contains(&(x as f32))));
        assert_eq!(buckets.len(), 100);
        assert_eq!(buckets.within(ScreenArea::everywhere()).count(), 100);
    }

    #[test]
    fn the_seen_area_is_the_screen_around_the_camera() {
        let mut scene = Scene::new(0.5, [640, 320]);
        scene.camera.pixels_per_unit = 32.0;
        scene.camera.centre = Vec2::new(3.0, 4.0);
        let area = ScreenArea::seen(&scene, 1.0);
        assert_eq!(area.low, Vec2::new(3.0 - 11.0, 4.0 - 6.0));
        assert_eq!(area.high, Vec2::new(3.0 + 11.0, 4.0 + 6.0));
        assert!(area.contains(Vec2::new(3.0, 4.0)));
        assert!(!area.overlaps(Vec2::new(20.0, 0.0), Vec2::new(30.0, 1.0)));
    }
}
