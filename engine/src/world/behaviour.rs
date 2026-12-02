use glam::{Vec2, Vec3};
use serde::Deserialize;

use crate::Glyph;
use crate::world::kinds::colour;
use crate::world::material::{Ripples, hash};
use crate::world::model::{Model, Vertex};
use crate::world::scatter::{SurfacePoint, posed_points, scatter};
use crate::world::shading::{Placement, View, point_glyphs};
use crate::world::water::Water;

/// A part of a level that moves on its own each step, such as water. It
/// draws its own faces in place of the part's, the same triangles in the
/// same order every step, so glyphs anchored to them stay on them.
pub trait Behaviour {
    fn step(&mut self, step: &Step);

    /// Its surface now, which hides what is behind it.
    fn triangles(&self) -> Vec<[Vertex; 3]>;

    fn glyphs(&self, view: &View) -> Vec<Glyph>;
}

/// What a behaviour knows about one step.
pub struct Step<'a> {
    pub seconds: f32,
    /// Seconds since the level started.
    pub time: f32,
    /// Points that push things aside, such as the feet of an animal wading.
    pub wading: &'a [Vec3],
}

/// Water filling a patch of faces, which wading and rain make ripple.
pub struct Pool {
    water: Water,
    points: Vec<SurfacePoint>,
    ripples: Ripples,
    raindrops_per_second: f32,
    raindrops: u32,
}

/// A pool's custom properties.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoolSettings {
    #[serde(default)]
    pub raindrops_per_second: f32,
    #[serde(default = "default_foam", deserialize_with = "colour")]
    pub foam_colour: Vec3,
}

fn default_foam() -> Vec3 {
    Vec3::new(0.8, 0.9, 1.0)
}

// World units between the water's grid points, and between its glyphs.
const CELL: f32 = 0.3;
const SPACING: f32 = 0.5;
// How far a wading point pushes the water each second, and how wide.
const WADING: f32 = 0.5;
const WADING_REACH: f32 = 0.9;
const RAINDROP: f32 = 1.2;
const RAINDROP_REACH: f32 = 0.7;

impl Pool {
    /// Water over `triangles`, which must be flat, in `colour`.
    pub fn new(
        triangles: &[[Vertex; 3]],
        colour: Vec3,
        settings: PoolSettings,
    ) -> Option<Self> {
        let water = Water::patch(triangles, CELL)?;
        let points = scatter(&Model::from_triangles(water.triangles()), SPACING);
        Some(Self {
            ripples: Ripples {
                colour,
                foam_colour: settings.foam_colour,
                level: water.level(),
            },
            water,
            points,
            raindrops_per_second: settings.raindrops_per_second,
            raindrops: 0,
        })
    }

    /// Drops land at a steady rate, each somewhere new but the same on every
    /// run.
    fn rain(&mut self, time: f32) {
        while (self.raindrops as f32) < time * self.raindrops_per_second {
            self.raindrops += 1;
            let seed = Vec2::new(self.raindrops as f32, 0.5);
            if let Some(at) = self.water.covered_point(hash(seed)) {
                self.water.press(at, RAINDROP, RAINDROP_REACH);
            }
        }
    }
}

impl Behaviour for Pool {
    fn step(&mut self, step: &Step) {
        let under: Vec<Vec2> = step
            .wading
            .iter()
            .filter(|point| point.z < self.water.level())
            .map(|point| point.truncate())
            .filter(|&ground| self.water.covers(ground))
            .collect();
        for ground in under {
            self.water
                .press(ground, WADING * step.seconds, WADING_REACH);
        }
        self.rain(step.time);
        self.water.step(step.seconds);
    }

    fn triangles(&self) -> Vec<[Vertex; 3]> {
        self.water.triangles()
    }

    fn glyphs(&self, view: &View) -> Vec<Glyph> {
        let points = posed_points(&self.points, &self.water.triangles());
        let still = Placement::turned(0.0, Vec3::ZERO);
        point_glyphs(&points, still, view, &self.ripples).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(size: f32, height: f32) -> Vec<[Vertex; 3]> {
        let vertex = |x: f32, y: f32| Vertex {
            position: Vec3::new(x, y, height),
            normal: Vec3::Z,
            uv: Vec2::ZERO,
        };
        let [a, b, c, d] = [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)]
            .map(|(x, y)| vertex(x, y));
        vec![[a, b, c], [a, c, d]]
    }

    fn settings() -> PoolSettings {
        PoolSettings {
            raindrops_per_second: 0.0,
            foam_colour: Vec3::ONE,
        }
    }

    #[test]
    fn wading_makes_waves_and_keeps_the_triangles() {
        let mut pool = Pool::new(&square(6.0, 1.0), Vec3::Z, settings()).unwrap();
        let before = pool.triangles();
        let feet = [Vec3::new(3.0, 3.0, 0.5)];
        for frame in 0..30 {
            pool.step(&Step {
                seconds: 1.0 / 60.0,
                time: frame as f32 / 60.0,
                wading: &feet,
            });
        }
        let after = pool.triangles();
        assert_eq!(before.len(), after.len());
        let moved = after
            .iter()
            .flatten()
            .any(|v| (v.position.z - 1.0).abs() > 1e-3);
        assert!(moved);
    }
}
