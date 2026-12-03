use std::cell::OnceCell;
use std::collections::HashSet;

use glam::{IVec2, Vec2, Vec3};

use crate::world::area::{Buckets, ScreenArea};
use crate::world::backdrop::{Backdrop, Surface};
use crate::world::behaviour::{Behaviour, Step};
use crate::world::heights::Heights;
use crate::world::kinds::{KindError, Kinds};
use crate::world::level::{Level, Marker};
use crate::world::material::Material;
use crate::world::model::{Model, Vertex};
use crate::world::occlusion::{DepthMap, ViewAxes};
use crate::world::paint::Paint;
use crate::world::scatter::{SurfacePoint, scatter};
use crate::world::shading::{PITCH, Placement, View, point_glyphs};
use crate::{Camera, Glyph};

/// A level ready to play: its grid, its free glyphs, its behaviours, what
/// hides what, and the ground to walk on. Everything a frame draws comes
/// from the squares on screen, so a large level costs no more per frame.
pub struct Stage {
    grid: Vec<GridPart>,
    backdrop: OnceCell<Backdrop>,
    free: Vec<FreePart>,
    behaviours: Vec<Box<dyn Behaviour>>,
    still: Buckets<[Vec3; 3]>,
    // How far a still triangle reaches from its middle, at most.
    still_reach: f32,
    heights: Heights,
    markers: Vec<Marker>,
    characters_per_metre: f32,
}

struct GridPart {
    triangles: Vec<[Vertex; 3]>,
    paint: Box<dyn Paint>,
    colour: Vec3,
}

struct FreePart {
    points: Buckets<SurfacePoint>,
    material: Box<dyn Material>,
}

// How far behind the nearest surface a grid glyph may be and still show.
const DEPTH_BIAS: f32 = 0.3;
// The side of the squares things are sorted into, in world units.
const SQUARE: f32 = 8.0;

impl Stage {
    pub fn new(level: Level, kinds: &Kinds) -> Result<Self, KindError> {
        let axes = ViewAxes::of(&Camera {
            pitch: PITCH,
            ..Camera::default()
        });
        let mut stage = Self::empty(level.markers, level.characters_per_metre);
        let mut still = Vec::new();
        for part in level.parts {
            let look = kinds.look(&part)?;
            if let Some(behaviour) = look.behaviour {
                stage.behaviours.push(behaviour);
                continue;
            }
            still.extend(part.triangles.iter().map(|t| t.map(|v| v.position)));
            if let Some(free) = look.free {
                let points =
                    coloured_points(&part.triangles, free.spacing, part.colour);
                let seen =
                    move |point: &SurfacePoint| axes.project(point.position).truncate();
                stage.free.push(FreePart {
                    points: Buckets::new(points, seen, SQUARE),
                    material: free.material,
                });
            }
            if let Some(paint) = look.grid {
                stage.grid.push(GridPart {
                    triangles: part.triangles,
                    paint,
                    colour: part.colour,
                });
            }
        }
        stage.heights = Heights::new(still.iter().copied());
        stage.still_reach = still.iter().map(|t| reach(t, axes)).fold(0.0, f32::max);
        let middle =
            move |t: &[Vec3; 3]| axes.project((t[0] + t[1] + t[2]) / 3.0).truncate();
        stage.still = Buckets::new(still, middle, SQUARE);
        Ok(stage)
    }

    fn empty(markers: Vec<Marker>, characters_per_metre: f32) -> Self {
        Self {
            grid: Vec::new(),
            backdrop: OnceCell::new(),
            free: Vec::new(),
            behaviours: Vec::new(),
            still: Buckets::new([], |_| Vec2::ZERO, SQUARE),
            still_reach: 0.0,
            heights: Heights::new([]),
            markers,
            characters_per_metre,
        }
    }

    pub fn marker(&self, name: &str) -> Option<&Marker> {
        self.markers.iter().find(|marker| marker.name == name)
    }

    pub fn characters_per_metre(&self) -> f32 {
        self.characters_per_metre
    }

    /// The ground to walk on: every still surface that faces up.
    pub fn heights(&self) -> &Heights {
        &self.heights
    }

    pub fn step(&mut self, step: &Step) {
        for behaviour in &mut self.behaviours {
            behaviour.step(step);
        }
    }

    /// What hides what is behind it in `area`: the still surfaces there and
    /// every behaviour's surface. A game adds its own moving things.
    pub fn solid_triangles(&self, area: ScreenArea) -> Vec<[Vec3; 3]> {
        let grown = ScreenArea {
            low: area.low - Vec2::splat(self.still_reach),
            high: area.high + Vec2::splat(self.still_reach),
        };
        let mut solid: Vec<[Vec3; 3]> = self.still.within(grown).copied().collect();
        for behaviour in &self.behaviours {
            let triangles = behaviour.triangles();
            solid.extend(triangles.iter().map(|t| t.map(|vertex| vertex.position)));
        }
        solid
    }

    /// The free glyphs in `area` and the behaviours' glyphs.
    pub fn free_glyphs(&self, view: &View, area: ScreenArea) -> Vec<Glyph> {
        let still = Placement::turned(0.0, Vec3::ZERO);
        let mut glyphs = Vec::new();
        for part in &self.free {
            let points: Vec<SurfacePoint> = part.points.within(area).copied().collect();
            let material = part.material.as_ref();
            glyphs.extend(point_glyphs(&points, still, view, material));
        }
        for behaviour in &self.behaviours {
            glyphs.extend(behaviour.glyphs(view));
        }
        glyphs
    }

    /// The grid's glyphs in `area` that nothing nearer hides and no glyph in
    /// `free` covers. The grid is made at the first call, which takes a
    /// while on a large level.
    pub fn grid_glyphs(
        &self,
        view: &View,
        area: ScreenArea,
        free: &[Glyph],
        depth: &DepthMap,
    ) -> Vec<Glyph> {
        let character_width = view.character_width;
        let backdrop = self
            .backdrop
            .get_or_init(|| self.build_backdrop(view.axes, character_width));
        let cell = |glyph: &Glyph| {
            let seen = view.axes.on_screen(glyph.position);
            (seen / Vec2::new(character_width, 1.0)).floor().as_ivec2()
        };
        let covered: HashSet<IVec2> = free.iter().map(cell).collect();
        backdrop
            .glyphs_within(area)
            .filter(|glyph| depth.is_visible(glyph.position, DEPTH_BIAS))
            .filter(|glyph| !covered.contains(&cell(glyph)))
            .copied()
            .collect()
    }

    fn build_backdrop(&self, axes: ViewAxes, character_width: f32) -> Backdrop {
        let surfaces: Vec<Surface> = self
            .grid
            .iter()
            .map(|part| Surface {
                triangles: &part.triangles,
                paint: part.paint.as_ref(),
                colour: part.colour,
            })
            .collect();
        Backdrop::new(&surfaces, axes, character_width)
    }
}

/// Points scattered `spacing` apart over the triangles, in `colour`.
fn coloured_points(
    triangles: &[[Vertex; 3]],
    spacing: f32,
    colour: Vec3,
) -> Vec<SurfacePoint> {
    let model = Model::from_triangles(triangles.to_vec());
    let mut points = scatter(&model, spacing);
    for point in &mut points {
        point.colour = colour;
    }
    points
}

/// How far the triangle's corners are from its middle on screen.
fn reach(triangle: &[Vec3; 3], axes: ViewAxes) -> f32 {
    let seen = triangle.map(|corner| axes.project(corner).truncate());
    let middle = (seen[0] + seen[1] + seen[2]) / 3.0;
    seen.iter()
        .map(|corner| corner.distance(middle))
        .fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    const MEADOW: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../game/assets/levels/meadow.glb"
    );

    #[test]
    fn the_meadow_becomes_a_stage() {
        let level = Level::load(Path::new(MEADOW)).unwrap();
        let stage = Stage::new(level, &Kinds::with_builtins()).unwrap();
        assert_eq!(stage.behaviours.len(), 1, "the pond");
        assert_eq!(stage.grid.len(), 4, "turf, dirt, walls and roof");
        assert_eq!(stage.free.len(), 2, "blades on the turf, and the egg");
        let ground = stage
            .heights()
            .ground_under(Vec3::new(30.0, -30.0, 1.0), 1.0);
        assert_eq!(ground, Some(0.0));
        assert!(stage.marker("Fox path").is_some());
    }
}
