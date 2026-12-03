use std::cell::OnceCell;
use std::collections::HashSet;
use std::f32::consts::{PI, TAU};
use std::path::Path;
use std::time::Duration;

use engine::glam::{IVec2, Vec2, Vec3};
use engine::{Game, Glyph, Input, KeyCode, Scene};

use crate::dressing::Clothes;
use crate::egg::Egg;
use crate::ground::{Ground, on_ring};
use crate::pond::Pond;
use engine::Camera;
use engine::world::area::{Buckets, ScreenArea};
use engine::world::backdrop::{Backdrop, Surface};
use engine::world::material::{Fur, Grass};
use engine::world::model::{Model, Vertex};
use engine::world::occlusion::{DepthMap, ViewAxes};
use engine::world::paint::Courses;
use engine::world::scatter::{SurfacePoint, posed_points, scatter};
use engine::world::shading::{
    PITCH, Placement, View, aim_camera, placed_points, placed_triangles, point_glyphs,
    push_back_to_front,
};
use engine::world::shapes;

const FOX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/models/Fox.glb");
const PIXELS_PER_UNIT: f32 = 22.0;
const FOX_SIZE: f32 = 18.0;
const SPACING: f32 = 0.45;
const FIELD_SIZE: f32 = 84.0;
const GRASS_SPACING: f32 = 0.9;
const DEPTH_CELL: f32 = 0.1;
// World units past the screen's edge that still count as on screen, for the
// far half of a glyph at the edge.
const SCREEN_MARGIN: f32 = 2.0;
// The side of the squares grass is sorted into, in world units.
const GRASS_BUCKET: f32 = 8.0;
// How far behind the nearest surface a grid glyph may be and still show.
const DEPTH_BIAS: f32 = 0.3;
const PATH_RADIUS: f32 = 11.0;
const PATH_WIDTH: f32 = 3.0;
// World units a second. The feet slide a little at other speeds.
const WALK_SPEED: f32 = 8.0;
const RUN_SPEED: f32 = 20.0;
// Fur lies towards the tail and down, in the fox's own axes. The fox faces
// along -y.
const COMBING: Vec3 = Vec3::new(0.0, 1.0, -0.6);
const GRASS_COLOUR: Vec3 = Vec3::new(0.12, 0.42, 0.1);
const TURF_COLOUR: Vec3 = Vec3::new(0.1, 0.38, 0.08);
const DIRT_COLOUR: Vec3 = Vec3::new(0.42, 0.28, 0.14);
const WIND: Vec2 = Vec2::new(1.0, 0.4);
// Free blades stand up out of the turf this close to the fox, and where the
// wind's crest is this strong.
const BLADES_NEAR_FOX: f32 = 5.0;
const BLADES_IN_GUST: f32 = 0.93;
const RUN_KEYS: [KeyCode; 2] = [KeyCode::ShiftLeft, KeyCode::ShiftRight];
// Outside the path, on the camera's left.
const EGG_AT: Vec2 = Vec2::new(-16.0, 5.0);
// Inside the path, behind the flag.
const HUT_AT: Vec3 = Vec3::new(-5.0, 4.0, 0.0);
const HUT_SIZE: Vec3 = Vec3::new(5.0, 4.0, 3.5);
const HUT_ROOF_RISE: f32 = 2.5;
const HUT_OVERHANG: f32 = 0.4;
// Snapshots step the cloth at the game's own update rate.
const SNAPSHOT_STEP: f32 = 1.0 / 60.0;

/// The Fox walking a circle on a dirt path through grass, the camera locked
/// on it. Hold Shift to run. The ground and buildings are drawn on a grid of
/// cells fixed to the world; the fox and anything moving are free glyphs
/// that clear the cells they cover. Dressed, it wears a cape and circles a
/// flag, both cloth in the wind.
pub struct WalkDemo {
    fox: Model,
    points: Vec<SurfacePoint>,
    field: Model,
    grass: Buckets<SurfacePoint>,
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
    hut: Option<(Model, Model)>,
    /// Built at the first frame, which knows the font's character width.
    backdrop: OnceCell<Backdrop>,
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
        let grass = scatter(&field, GRASS_SPACING).into_iter().filter(|point| {
            !on_ring(point.position.truncate(), PATH_RADIUS, PATH_WIDTH)
        });
        let axes = ViewAxes::of(&Camera {
            pitch: PITCH,
            ..Camera::default()
        });
        let seen = move |point: &SurfacePoint| axes.project(point.position).truncate();
        let grass = Buckets::new(grass, seen, GRASS_BUCKET);
        Self {
            walk: clip("Walk"),
            run: clip("Run"),
            points: scatter(&fox, SPACING),
            grass,
            fox,
            field,
            along_path: 0.0,
            running: false,
            clip_time: 0.0,
            time: 0.0,
            clothes: None,
            pond: None,
            egg: None,
            hut: None,
            backdrop: OnceCell::new(),
        }
    }

    pub fn dressed(mut self) -> Self {
        let (_, worn) = self.posed();
        self.clothes = Some(Clothes::new(&self.points, &worn, WIND, Vec3::ZERO));
        self
    }

    /// Adds a pond on the side of the path nearest the camera, which the fox
    /// wades through.
    pub fn with_pond(mut self) -> Self {
        self.pond = Some(Pond::new(Vec2::new(0.0, -PATH_RADIUS)));
        self
    }

    /// Every feature at once: the cape and flag, the pond, a scaled egg
    /// beside the path and a hut inside it.
    pub fn showcase() -> Self {
        let mut demo = Self::new().dressed().with_pond();
        demo.egg = Some(Egg::new(EGG_AT));
        demo.hut = Some(shapes::hut(HUT_AT, HUT_SIZE, HUT_ROOF_RISE, HUT_OVERHANG));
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

    /// The ground, the path and the hut on the world's grid of cells.
    fn build_backdrop(&self, axes: ViewAxes, character_width: f32) -> Backdrop {
        let ground = Ground {
            turf: TURF_COLOUR,
            dirt: DIRT_COLOUR,
            path_radius: PATH_RADIUS,
            path_width: PATH_WIDTH,
        };
        let stone = Courses {
            brick: Vec3::new(0.1, 0.09, 0.08),
            joint: Vec3::new(0.7, 0.65, 0.55),
            cells_wide: 3.0,
        };
        let tiles = Courses {
            brick: Vec3::new(0.12, 0.04, 0.02),
            joint: Vec3::new(0.85, 0.3, 0.15),
            cells_wide: 2.0,
        };
        let mut surfaces = vec![Surface {
            triangles: &self.field.triangles,
            paint: &ground,
            colour: Vec3::ONE,
        }];
        if let Some((walls, roof)) = &self.hut {
            surfaces.push(Surface {
                triangles: &walls.triangles,
                paint: &stone,
                colour: Vec3::ONE,
            });
            surfaces.push(Surface {
                triangles: &roof.triangles,
                paint: &tiles,
                colour: Vec3::ONE,
            });
        }
        Backdrop::new(&surfaces, axes, character_width)
    }

    /// Everything that hides what is behind it, placed in the world.
    fn solid_triangles(&self, pose: &[[Vertex; 3]]) -> Vec<[Vec3; 3]> {
        let still = Placement::turned(0.0, Vec3::ZERO);
        let mut triangles = placed_triangles(pose, self.placement());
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
        if let Some((walls, roof)) = &self.hut {
            triangles.extend(placed_triangles(&walls.triangles, still));
            triangles.extend(placed_triangles(&roof.triangles, still));
        }
        triangles
    }

    /// The glyphs that move: the fox, its cloth, the water, the egg, and the
    /// grass blades that stand up out of the turf.
    fn free_glyphs(
        &self,
        pose: &[[Vertex; 3]],
        view: &View,
        area: ScreenArea,
    ) -> Vec<Glyph> {
        let fur = Fur { combed: COMBING };
        let posed = posed_points(&self.points, pose);
        let fox = point_glyphs(&posed, self.placement(), view, &fur);
        let mut glyphs: Vec<Glyph> = fox.collect();
        glyphs.extend(self.blades(view, area));
        if let Some(clothes) = &self.clothes {
            glyphs.extend(clothes.glyphs(view));
        }
        if let Some(pond) = &self.pond {
            glyphs.extend(pond.glyphs(view));
        }
        if let Some(egg) = &self.egg {
            glyphs.extend(egg.glyphs(view));
        }
        glyphs
    }

    /// Blades pushed aside around the fox and bent where the wind's crest
    /// passes. Elsewhere the turf on the grid stands in for them.
    fn blades(&self, view: &View, area: ScreenArea) -> Vec<Glyph> {
        let fox = self.placement().offset.truncate();
        let grass = Grass {
            colour: GRASS_COLOUR,
            wind: WIND,
        };
        let stirred: Vec<SurfacePoint> = self
            .grass
            .within(area)
            .filter(|point| {
                let ground = point.position.truncate();
                let near_fox = ground.distance(fox) < BLADES_NEAR_FOX;
                near_fox || grass.gust(ground, self.time) > BLADES_IN_GUST
            })
            .copied()
            .collect();
        let still = Placement::turned(0.0, Vec3::ZERO);
        point_glyphs(&stirred, still, view, &grass).collect()
    }
}

/// The grid glyphs that nothing nearer hides and no free glyph covers.
fn uncovered<'a>(
    grid: impl Iterator<Item = &'a Glyph> + 'a,
    free: &[Glyph],
    depth: &'a DepthMap,
    axes: ViewAxes,
    character_width: f32,
) -> impl Iterator<Item = Glyph> + 'a {
    let cell = move |glyph: &Glyph| {
        let seen = axes.on_screen(glyph.position);
        (seen / Vec2::new(character_width, 1.0)).floor().as_ivec2()
    };
    let covered: HashSet<IVec2> = free.iter().map(cell).collect();
    grid.filter(move |glyph| depth.is_visible(glyph.position, DEPTH_BIAS))
        .filter(move |glyph| !covered.contains(&cell(glyph)))
        .copied()
}

impl Game for WalkDemo {
    fn update(&mut self, step: Duration, input: &Input) {
        self.running = RUN_KEYS.iter().any(|&key| input.key_held(key));
        self.advance(step.as_secs_f32());
    }

    fn draw(&self, scene: &mut Scene) {
        let fox = self.placement().offset;
        aim_camera(scene, PIXELS_PER_UNIT, fox + Vec3::Z * FOX_SIZE / 5.0);
        let axes = ViewAxes::of(&scene.camera);
        let character_width = scene.character_width();
        let backdrop = self
            .backdrop
            .get_or_init(|| self.build_backdrop(axes, character_width));
        let (pose, _) = self.posed();
        let area = ScreenArea::seen(scene, SCREEN_MARGIN);
        let solid = self.solid_triangles(&pose);
        let depth = DepthMap::within(&solid, axes, DEPTH_CELL, area);
        let view = View {
            axes,
            depth: Some(&depth),
            time: self.time,
            character_width,
            actors: &[fox],
        };
        let mut glyphs = self.free_glyphs(&pose, &view, area);
        let grid = backdrop.glyphs_within(area);
        let grid = uncovered(grid, &glyphs, &depth, axes, character_width);
        glyphs.extend(grid.collect::<Vec<_>>());
        push_back_to_front(scene, glyphs);
    }
}
