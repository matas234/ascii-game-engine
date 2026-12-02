//! The fox walks a level made in Blender: the grid, the grass, the pond,
//! the egg and the hut all come from the file and its materials' kinds.

use std::f32::consts::{PI, TAU};
use std::path::Path;
use std::time::Duration;

use engine::glam::{Vec2, Vec3};
use engine::world::area::ScreenArea;
use engine::world::behaviour::Step;
use engine::world::kinds::Kinds;
use engine::world::level::Level;
use engine::world::material::Fur;
use engine::world::model::{Model, Vertex};
use engine::world::occlusion::{DepthMap, ViewAxes};
use engine::world::scatter::{SurfacePoint, posed_points, scatter};
use engine::world::shading::{
    Placement, View, aim_camera, placed_points, placed_triangles, point_glyphs,
    push_back_to_front,
};
use engine::world::stage::Stage;
use engine::{Game, Input, KeyCode, Scene};

use crate::dressing::Clothes;

const LEVEL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/levels/meadow.glb");
const FOX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/models/Fox.glb");
const FOX_SIZE: f32 = 18.0;
const SPACING: f32 = 0.45;
const PIXELS_PER_UNIT: f32 = 22.0;
const DEPTH_CELL: f32 = 0.1;
// World units past the screen's edge that still count as on screen.
const SCREEN_MARGIN: f32 = 2.0;
// The highest ground the fox steps onto: hills, not roofs.
const STEP_HEIGHT: f32 = 3.0;
const WALK_SPEED: f32 = 8.0;
const RUN_SPEED: f32 = 20.0;
// Fur lies towards the tail and down, in the fox's own axes.
const COMBING: Vec3 = Vec3::new(0.0, 1.0, -0.6);
const WIND: Vec2 = Vec2::new(1.0, 0.4);
const RUN_KEYS: [KeyCode; 2] = [KeyCode::ShiftLeft, KeyCode::ShiftRight];
const SNAPSHOT_STEP: f32 = 1.0 / 60.0;

pub struct LevelDemo {
    stage: Stage,
    fox: Model,
    points: Vec<SurfacePoint>,
    walk: usize,
    run: usize,
    clothes: Clothes,
    path_centre: Vec2,
    path_radius: f32,
    along_path: f32,
    running: bool,
    clip_time: f32,
    time: f32,
}

impl LevelDemo {
    pub fn new() -> Self {
        let level = Level::load(Path::new(LEVEL))
            .unwrap_or_else(|error| panic!("{LEVEL}: {error}"));
        let stage = Stage::new(level, &Kinds::with_builtins())
            .unwrap_or_else(|error| panic!("{LEVEL}: {error}"));
        let fox = Model::load(Path::new(FOX), FOX_SIZE)
            .unwrap_or_else(|error| panic!("{FOX}: {error}"));
        let clip = |name| {
            fox.animation(name)
                .unwrap_or_else(|| panic!("{FOX} has no {name} animation"))
        };
        let path = stage.marker("Fox path").expect("the level has a Fox path");
        let radius = path.properties["radius"].as_f64().expect("a path radius");
        let flag = stage
            .marker("Flag")
            .map_or(Vec3::ZERO, |flag| flag.position);
        let path_centre = path.position.truncate();
        let path_radius = radius as f32 * stage.characters_per_metre();
        let (walk, run) = (clip("Walk"), clip("Run"));
        let points = scatter(&fox, SPACING);
        let start = standing(&stage, path_centre, path_radius, 0.0);
        let worn = placed_points(&posed_points(&points, &fox.posed(walk, 0.0)), start);
        Self {
            clothes: Clothes::new(&points, &worn, WIND, flag),
            walk,
            run,
            points,
            path_centre,
            path_radius,
            stage,
            fox,
            along_path: 0.0,
            running: false,
            clip_time: 0.0,
            time: 0.0,
        }
    }

    /// Moves the fox `seconds` along in update-sized steps, for snapshots.
    pub fn after(mut self, seconds: f32) -> Self {
        for _ in 0..(seconds / SNAPSHOT_STEP) as u32 {
            self.advance(SNAPSHOT_STEP);
        }
        self
    }

    fn advance(&mut self, seconds: f32) {
        let speed = if self.running { RUN_SPEED } else { WALK_SPEED };
        let turn = speed / self.path_radius * seconds;
        self.along_path = (self.along_path + turn) % TAU;
        self.clip_time += seconds;
        self.time += seconds;
        let (_, worn) = self.posed();
        self.clothes.step(seconds, &worn, WIND, self.time);
        let wading: Vec<Vec3> = worn.iter().map(|point| point.position).collect();
        self.stage.step(&Step {
            seconds,
            time: self.time,
            wading: &wading,
        });
    }

    fn posed(&self) -> (Vec<[Vertex; 3]>, Vec<SurfacePoint>) {
        let clip = if self.running { self.run } else { self.walk };
        let pose = self.fox.posed(clip, self.clip_time);
        let worn = placed_points(&posed_points(&self.points, &pose), self.placement());
        (pose, worn)
    }

    fn placement(&self) -> Placement {
        let Self {
            path_centre,
            path_radius,
            along_path,
            ..
        } = *self;
        standing(&self.stage, path_centre, path_radius, along_path)
    }
}

/// On the path `along` radians round, facing along it, standing on the
/// ground there. The fox's -y turns to the direction of travel.
fn standing(stage: &Stage, centre: Vec2, radius: f32, along: f32) -> Placement {
    let on_path = centre + Vec2::from_angle(along) * radius;
    let ground = stage
        .heights()
        .ground_under(on_path.extend(0.0), STEP_HEIGHT);
    Placement::turned(along + PI, on_path.extend(ground.unwrap_or(0.0)))
}

impl Game for LevelDemo {
    fn update(&mut self, step: Duration, input: &Input) {
        self.running = RUN_KEYS.iter().any(|&key| input.key_held(key));
        self.advance(step.as_secs_f32());
    }

    fn draw(&self, scene: &mut Scene) {
        let fox = self.placement().offset;
        aim_camera(scene, PIXELS_PER_UNIT, fox + Vec3::Z * FOX_SIZE / 5.0);
        let axes = ViewAxes::of(&scene.camera);
        let area = ScreenArea::seen(scene, SCREEN_MARGIN);
        let (pose, _) = self.posed();
        let mut solid = self.stage.solid_triangles(area);
        solid.extend(placed_triangles(&pose, self.placement()));
        solid.extend(self.clothes.triangles());
        let depth = DepthMap::within(&solid, axes, DEPTH_CELL, area);
        let view = View {
            axes,
            depth: Some(&depth),
            time: self.time,
            character_width: scene.character_width(),
            actors: &[fox],
        };
        let posed = posed_points(&self.points, &pose);
        let fur = Fur { combed: COMBING };
        let mut glyphs: Vec<_> =
            point_glyphs(&posed, self.placement(), &view, &fur).collect();
        glyphs.extend(self.clothes.glyphs(&view));
        glyphs.extend(self.stage.free_glyphs(&view, area));
        let grid = self.stage.grid_glyphs(&view, area, &glyphs, &depth);
        glyphs.extend(grid);
        push_back_to_front(scene, glyphs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fox_walks_over_the_hill_on_the_path() {
        let demo = LevelDemo::new();
        // The fox starts on the east side of the path, on top of the hill.
        let on_hill = demo.placement().offset.z;
        assert!((on_hill - 1.6).abs() < 0.05, "{on_hill}");
        let later = demo.after(1.0).placement().offset.z;
        assert!(later < on_hill, "{later}");
    }
}
