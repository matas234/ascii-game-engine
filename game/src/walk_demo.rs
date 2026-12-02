use std::f32::consts::{PI, TAU};
use std::path::Path;
use std::time::Duration;

use engine::glam::{Vec2, Vec3};
use engine::{Game, Input, KeyCode, Scene};

use crate::dressing::Clothes;
use crate::egg::Egg;
use crate::material::{Fur, Grass};
use crate::model::{Model, Vertex};
use crate::occlusion::{DepthMap, ViewAxes};
use crate::pond::Pond;
use crate::scatter::{SurfacePoint, posed_points, scatter};
use crate::shading::{
    Placement, View, aim_camera, placed_points, placed_triangles, point_glyphs,
    push_back_to_front,
};
use crate::shapes;

const FOX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/models/Fox.glb");
const PIXELS_PER_UNIT: f32 = 22.0;
const FOX_SIZE: f32 = 18.0;
const SPACING: f32 = 0.45;
const FIELD_SIZE: f32 = 48.0;
const GRASS_SPACING: f32 = 0.9;
const DEPTH_CELL: f32 = 0.1;
const PATH_RADIUS: f32 = 11.0;
// World units a second. The feet slide a little at other speeds.
const WALK_SPEED: f32 = 8.0;
const RUN_SPEED: f32 = 20.0;
// Fur lies towards the tail and down, in the fox's own axes. The fox faces
// along -y.
const COMBING: Vec3 = Vec3::new(0.0, 1.0, -0.6);
const GRASS_COLOUR: Vec3 = Vec3::new(0.12, 0.42, 0.1);
const WIND: Vec2 = Vec2::new(1.0, 0.4);
const RUN_KEYS: [KeyCode; 2] = [KeyCode::ShiftLeft, KeyCode::ShiftRight];
// Outside the path, on the camera's left.
const EGG_AT: Vec2 = Vec2::new(-16.0, 5.0);
// Snapshots step the cloth at the game's own update rate.
const SNAPSHOT_STEP: f32 = 1.0 / 60.0;

/// The Fox walking a circle through grass, its skinned animation moving the
/// glyphs fixed to its surface. Hold Shift to run. Dressed, it wears a cape
/// and circles a flag, both cloth in the wind.
pub struct WalkDemo {
    fox: Model,
    points: Vec<SurfacePoint>,
    field: Model,
    grass: Vec<SurfacePoint>,
    walk: usize,
    run: usize,
    /// Radians around the path.
    along_path: f32,
    running: bool,
    clip_time: f32,
    time: f32,
    clothes: Option<Clothes>,
    pond: Option<Pond>,
    egg: Option<Egg>,
}

impl WalkDemo {
    pub fn new() -> Self {
        let fox = Model::load(Path::new(FOX), FOX_SIZE)
            .unwrap_or_else(|error| panic!("{FOX}: {error}"));
        let field = shapes::ground(FIELD_SIZE, 8);
        let clip = |name| {
            fox.animation(name)
                .unwrap_or_else(|| panic!("{FOX} has no {name} animation"))
        };
        Self {
            walk: clip("Walk"),
            run: clip("Run"),
            points: scatter(&fox, SPACING),
            grass: scatter(&field, GRASS_SPACING),
            fox,
            field,
            along_path: 0.0,
            running: false,
            clip_time: 0.0,
            time: 0.0,
            clothes: None,
            pond: None,
            egg: None,
        }
    }

    pub fn dressed(mut self) -> Self {
        let (_, worn) = self.posed();
        self.clothes = Some(Clothes::new(&self.points, &worn, WIND));
        self
    }

    /// Adds a pond on the side of the path nearest the camera, which the fox
    /// wades through.
    pub fn with_pond(mut self) -> Self {
        self.pond = Some(Pond::new(Vec2::new(0.0, -PATH_RADIUS)));
        self
    }

    /// Every feature at once: the cape and flag, the pond and a scaled egg
    /// beside the path.
    pub fn showcase() -> Self {
        let mut demo = Self::new().dressed().with_pond();
        demo.egg = Some(Egg::new(EGG_AT));
        demo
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
        self.along_path = (self.along_path + speed / PATH_RADIUS * seconds) % TAU;
        self.clip_time += seconds;
        self.time += seconds;
        if self.clothes.is_none() && self.pond.is_none() {
            return;
        }
        let (_, worn) = self.posed();
        if let Some(clothes) = &mut self.clothes {
            clothes.step(seconds, &worn, WIND, self.time);
        }
        if let Some(pond) = &mut self.pond {
            pond.step(seconds, &worn, self.time);
        }
    }

    /// The fox's triangles as the clip poses them now, and its surface
    /// points posed and placed in the world.
    fn posed(&self) -> (Vec<[Vertex; 3]>, Vec<SurfacePoint>) {
        let clip = if self.running { self.run } else { self.walk };
        let pose = self.fox.posed(clip, self.clip_time);
        let worn = placed_points(&posed_points(&self.points, &pose), self.placement());
        (pose, worn)
    }

    /// On the path, facing along it: the fox's -y turns to the direction of
    /// travel, anticlockwise.
    fn placement(&self) -> Placement {
        let on_path = Vec2::from_angle(self.along_path) * PATH_RADIUS;
        Placement::turned(self.along_path + PI, on_path.extend(0.0))
    }
}

impl Game for WalkDemo {
    fn update(&mut self, step: Duration, input: &Input) {
        self.running = RUN_KEYS.iter().any(|&key| input.key_held(key));
        self.advance(step.as_secs_f32());
    }

    fn draw(&self, scene: &mut Scene) {
        aim_camera(scene, PIXELS_PER_UNIT, Vec3::new(0.0, 0.0, FOX_SIZE / 5.0));
        let (pose, worn) = self.posed();
        let placement = self.placement();
        let still = Placement::turned(0.0, Vec3::ZERO);
        let mut triangles = placed_triangles(&pose, placement);
        triangles.extend(placed_triangles(&self.field.triangles, still));
        if let Some(clothes) = &self.clothes {
            triangles.extend(clothes.triangles());
        }
        if let Some(pond) = &self.pond {
            triangles.extend(pond.triangles());
        }
        if let Some(egg) = &self.egg {
            triangles.extend(egg.triangles());
        }
        let axes = ViewAxes::of(&scene.camera);
        let depth = DepthMap::new(&triangles, axes, DEPTH_CELL);
        let view = View {
            axes,
            depth: Some(&depth),
            time: self.time,
        };
        let fur = Fur {
            combed: placement.rotation * COMBING,
        };
        let grass = Grass {
            colour: GRASS_COLOUR,
            wind: WIND,
        };
        let mut glyphs: Vec<_> = point_glyphs(&worn, still, &view, &fur).collect();
        glyphs.extend(point_glyphs(&self.grass, still, &view, &grass));
        if let Some(clothes) = &self.clothes {
            glyphs.extend(clothes.glyphs(&view));
        }
        if let Some(pond) = &self.pond {
            glyphs.extend(pond.glyphs(&view));
        }
        if let Some(egg) = &self.egg {
            glyphs.extend(egg.glyphs(&view));
        }
        push_back_to_front(scene, glyphs);
    }
}
