use engine::Glyph;
use engine::glam::{Vec2, Vec3};

use engine::world::material::{Ripples, hash};
use engine::world::model::Model;
use engine::world::scatter::{SurfacePoint, posed_points, scatter};
use engine::world::shading::{Placement, View, placed_triangles, point_glyphs};
use engine::world::water::Water;

const RADIUS: f32 = 7.5;
// Water up to the fox's ankles.
const LEVEL: f32 = 1.4;
const CELL: f32 = 0.3;
const SPACING: f32 = 0.5;
// How far a wading leg pushes the water each second, and how wide.
const WADING: f32 = 0.5;
const WADING_REACH: f32 = 0.9;
const RAINDROPS_PER_SECOND: f32 = 2.5;
const RAINDROP: f32 = 1.2;
const RAINDROP_REACH: f32 = 0.7;

/// A pond the fox wades through, rained on.
pub struct Pond {
    centre: Vec2,
    water: Water,
    points: Vec<SurfacePoint>,
    ripples: Ripples,
    raindrops: u32,
}

impl Pond {
    pub fn new(centre: Vec2) -> Self {
        let water = Water::new(centre, RADIUS, LEVEL, CELL);
        let points = scatter(&Model::from_triangles(water.triangles()), SPACING);
        Self {
            centre,
            water,
            points,
            ripples: Ripples {
                colour: Vec3::new(0.15, 0.4, 0.85),
                foam_colour: Vec3::new(0.8, 0.9, 1.0),
                level: LEVEL,
            },
            raindrops: 0,
        }
    }

    /// Moves the water on by `seconds`. Points of `wading` below the
    /// surface push it down where they are.
    pub fn step(&mut self, seconds: f32, wading: &[SurfacePoint], time: f32) {
        let under: Vec<Vec2> = wading
            .iter()
            .filter(|point| point.position.z < self.water.level())
            .map(|point| point.position.truncate())
            .filter(|&ground| self.water.covers(ground))
            .collect();
        for ground in under {
            self.water.press(ground, WADING * seconds, WADING_REACH);
        }
        self.rain(time);
        self.water.step(seconds);
    }

    /// Drops land at a steady rate, each somewhere new but the same on every
    /// run.
    fn rain(&mut self, time: f32) {
        while (self.raindrops as f32) < time * RAINDROPS_PER_SECOND {
            self.raindrops += 1;
            let seed = Vec2::new(self.raindrops as f32, 0.5);
            let angle = hash(seed) * std::f32::consts::TAU;
            let out = hash(seed + Vec2::Y).sqrt() * RADIUS;
            let at = self.centre + Vec2::from_angle(angle) * out;
            self.water.press(at, RAINDROP, RAINDROP_REACH);
        }
    }

    /// The water's surface, which hides what is under it.
    pub fn triangles(&self) -> Vec<[Vec3; 3]> {
        placed_triangles(&self.water.triangles(), Placement::turned(0.0, Vec3::ZERO))
    }

    pub fn glyphs(&self, view: &View) -> Vec<Glyph> {
        let points = posed_points(&self.points, &self.water.triangles());
        let still = Placement::turned(0.0, Vec3::ZERO);
        point_glyphs(&points, still, view, &self.ripples).collect()
    }
}
