use engine::Glyph;
use engine::glam::{Vec2, Vec3};

use engine::world::material::Scales;
use engine::world::model::Model;
use engine::world::scatter::{SurfacePoint, scatter};
use engine::world::shading::{Placement, View, placed_triangles, point_glyphs};
use engine::world::shapes;

const RADIUS: f32 = 3.5;
const SPACING: f32 = 0.5;
const SCALES: Vec2 = Vec2::new(28.0, 14.0);
const RIMS: Vec3 = Vec3::new(0.3, 0.85, 0.75);
const COLOUR: Vec3 = Vec3::new(0.1, 0.35, 0.4);

/// A dragon egg covered in scales, resting on the ground.
pub struct Egg {
    model: Model,
    points: Vec<SurfacePoint>,
    placement: Placement,
}

impl Egg {
    pub fn new(at: Vec2) -> Self {
        let model = shapes::sphere(RADIUS, 24, 48);
        let mut points = scatter(&model, SPACING);
        for point in &mut points {
            point.colour = COLOUR;
        }
        Self {
            model,
            points,
            placement: Placement::turned(0.0, at.extend(0.0)),
        }
    }

    /// The egg's surface, which hides what is behind it.
    pub fn triangles(&self) -> Vec<[Vec3; 3]> {
        placed_triangles(&self.model.triangles, self.placement)
    }

    pub fn glyphs(&self, view: &View) -> Vec<Glyph> {
        let scales = Scales {
            per_uv: SCALES,
            rim_colour: RIMS,
        };
        point_glyphs(&self.points, self.placement, view, &scales).collect()
    }
}
