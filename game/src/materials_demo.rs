use std::path::Path;
use std::time::Duration;

use engine::glam::{Vec2, Vec3};
use engine::{Game, Input, Scene};

use engine::world::material::{Fur, Grass, Material, Scales};
use engine::world::model::Model;
use engine::world::occlusion::{DepthMap, ViewAxes};
use engine::world::scatter::{SurfacePoint, scatter};
use engine::world::shading::{
    Placement, View, aim_camera, placed_triangles, point_glyphs, push_back_to_front,
};
use engine::world::shapes;

const FOX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/models/Fox.glb");
const PIXELS_PER_UNIT: f32 = 24.0;
const FOX_SIZE: f32 = 18.0;
const FOX_TURN: f32 = 1.1;
const EGG_RADIUS: f32 = 4.0;
const FIELD_SIZE: f32 = 40.0;
const SPACING: f32 = 0.5;
const GRASS_SPACING: f32 = 0.9;
const DEPTH_CELL: f32 = 0.1;
// Fur lies towards the tail and down, in the fox's own axes.
const FOX_COMBING: Vec3 = Vec3::new(0.0, 1.0, -0.6);
const GRASS_COLOUR: Vec3 = Vec3::new(0.12, 0.42, 0.1);
const WIND: Vec2 = Vec2::new(1.0, 0.4);
const EGG_SCALES: Vec2 = Vec2::new(28.0, 14.0);
const EGG_RIMS: Vec3 = Vec3::new(0.3, 0.85, 0.75);
const EGG_COLOUR: Vec3 = Vec3::new(0.1, 0.35, 0.4);

/// A fox with fur, a scaled dragon egg and a field of grass in the wind:
/// each surface's material picks its glyphs from the light, the surface's
/// direction, its uv and the time.
pub struct MaterialsDemo {
    fox: Object,
    egg: Object,
    field: Object,
    time: f32,
}

struct Object {
    model: Model,
    points: Vec<SurfacePoint>,
    placement: Placement,
}

impl Object {
    fn new(model: Model, spacing: f32, placement: Placement) -> Self {
        let points = scatter(&model, spacing);
        Self {
            model,
            points,
            placement,
        }
    }

    fn painted(mut self, colour: Vec3) -> Self {
        for point in &mut self.points {
            point.colour = colour;
        }
        self
    }
}

impl MaterialsDemo {
    pub fn new() -> Self {
        let fox = Model::load(Path::new(FOX), FOX_SIZE)
            .unwrap_or_else(|error| panic!("{FOX}: {error}"));
        let egg = shapes::sphere(EGG_RADIUS, 24, 48);
        let field = shapes::ground(FIELD_SIZE, 8);
        let egg_place = Placement::turned(0.0, Vec3::new(13.0, 4.0, 0.0));
        Self {
            fox: Object::new(fox, SPACING, Placement::turned(FOX_TURN, Vec3::ZERO)),
            egg: Object::new(egg, SPACING, egg_place).painted(EGG_COLOUR),
            field: Object::new(
                field,
                GRASS_SPACING,
                Placement::turned(0.0, Vec3::new(4.0, 2.0, 0.0)),
            ),
            time: 0.0,
        }
    }

    fn objects(&self) -> [&Object; 3] {
        [&self.fox, &self.egg, &self.field]
    }
}

impl Game for MaterialsDemo {
    fn update(&mut self, step: Duration, _input: &Input) {
        self.time += step.as_secs_f32();
    }

    fn draw(&self, scene: &mut Scene) {
        aim_camera(scene, PIXELS_PER_UNIT, Vec3::new(4.0, 0.0, 3.0));
        let triangles: Vec<[Vec3; 3]> = self
            .objects()
            .iter()
            .flat_map(|object| {
                placed_triangles(&object.model.triangles, object.placement)
            })
            .collect();
        let axes = ViewAxes::of(&scene.camera);
        let depth = DepthMap::new(&triangles, axes, DEPTH_CELL);
        let view = View {
            axes,
            depth: Some(&depth),
            time: self.time,
            character_width: scene.character_width(),
            actors: &[],
        };
        let fur = Fur {
            combed: FOX_COMBING,
        };
        let scales = Scales {
            per_uv: EGG_SCALES,
            rim_colour: EGG_RIMS,
        };
        let grass = Grass {
            colour: GRASS_COLOUR,
            wind: WIND,
        };
        let materials: [&dyn Material; 3] = [&fur, &scales, &grass];
        let glyphs = self
            .objects()
            .into_iter()
            .zip(materials)
            .flat_map(|(object, material)| {
                point_glyphs(&object.points, object.placement, &view, material)
            })
            .collect();
        push_back_to_front(scene, glyphs);
    }
}
