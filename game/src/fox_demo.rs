use std::f32::consts::TAU;
use std::path::Path;
use std::time::Duration;

use engine::glam::Vec3;
use engine::{Game, Input, Scene};

use engine::world::material::Shaded;
use engine::world::model::Model;
use engine::world::occlusion::{DepthMap, ViewAxes};
use engine::world::scatter::{SurfacePoint, scatter};
use engine::world::shading::{
    Placement, View, aim_camera, ground_glyphs, placed_triangles, point_glyphs,
    push_back_to_front,
};

const FOX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/models/Fox.glb");
const PIXELS_PER_UNIT: f32 = 26.0;
// The fox's length, nose to tail, in world units.
const SIZE: f32 = 24.0;
// No two surface points are closer than this, in world units.
const SPACING: f32 = 0.5;
// Radians a second, around the vertical axis.
const SPIN_SPEED: f32 = 0.35;
// Side of a depth map cell, in world units.
const DEPTH_CELL: f32 = 0.1;

/// The Fox sample model as glyphs fixed to its surface, turning slowly under
/// a fixed, tilted camera. Parts of the fox hide the points behind them.
pub struct FoxDemo {
    model: Model,
    points: Vec<SurfacePoint>,
    spin: f32,
}

impl FoxDemo {
    pub fn new() -> Self {
        let model = Model::load(Path::new(FOX), SIZE)
            .unwrap_or_else(|error| panic!("{FOX}: {error}"));
        let points = scatter(&model, SPACING);
        Self {
            model,
            points,
            spin: 0.0,
        }
    }

    /// Turns the fox to `spin` radians, for snapshots.
    pub fn turned(mut self, spin: f32) -> Self {
        self.spin = spin;
        self
    }
}

impl Game for FoxDemo {
    fn update(&mut self, step: Duration, _input: &Input) {
        self.spin = (self.spin + SPIN_SPEED * step.as_secs_f32()) % TAU;
    }

    fn draw(&self, scene: &mut Scene) {
        aim_camera(scene, PIXELS_PER_UNIT, Vec3::new(0.0, 0.0, SIZE / 5.0));
        let placement = Placement::turned(self.spin, Vec3::ZERO);
        let triangles = placed_triangles(&self.model.triangles, placement);
        let axes = ViewAxes::of(&scene.camera);
        let depth = DepthMap::new(&triangles, axes, DEPTH_CELL);
        let view = View {
            axes,
            depth: Some(&depth),
            time: 0.0,
            character_width: scene.character_width(),
            actors: &[],
        };
        let fox = point_glyphs(&self.points, placement, &view, &Shaded);
        let glyphs = ground_glyphs().chain(fox).collect();
        push_back_to_front(scene, glyphs);
    }
}
