use glam::{Vec2, Vec3, vec2, vec3};

use super::{Level, LevelId, LevelMemory, PieceId};
use crate::asset::{Marker, Model, Part, Properties, Vertex};
use crate::glyph::CellSize;
use crate::material::{Material, Shader};
use crate::scene::{
    Area, Body, BodyError, Capsule, Light, Object, ObjectId, Region, Root, Shape,
    SwarmRule, Transform, Water, World, Zone,
};
use crate::{Settings, shader};

const SECONDS: f32 = 1.0 / 60.0;
const FAR: Vec3 = vec3(100.0, -50.0, 7.0);

#[derive(Settings)]
struct Plain;

impl Material for Plain {
    const SHADER: Shader = shader!("tests/shaders/checks.wgsl");
}

#[derive(Settings)]
struct Moss;

impl SwarmRule for Moss {
    const SHADER: Shader = shader!("tests/shaders/spark.wgsl");

    fn size(&self) -> CellSize {
        CellSize::Small
    }
}

/// A box of one material that stands on its origin.
fn block(material: &str, size: Vec3) -> Model {
    let corner = |index: u32| {
        let side = |bit: u32| ((index >> bit) & 1) as f32;
        vec3(side(0) - 0.5, side(1) - 0.5, side(2)) * size
    };
    let vertices = (0..8).map(|index| Vertex {
        position: corner(index),
        ..Vertex::default()
    });
    let part = Part {
        material: material.to_owned(),
        texture: None,
        vertices: vertices.collect(),
        indices: vec![
            0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0,
            4, 2, 2, 4, 6, 1, 3, 5, 3, 7, 5,
        ],
    };
    Model::new(vec![part], None).unwrap()
}

fn marker(name: &str, position: Vec3) -> Marker {
    Marker {
        name: name.to_owned(),
        transform: Transform {
            position,
            ..Transform::default()
        },
        properties: Properties::default(),
    }
}

/// A floor of turf whose top is at zero, with a crate above it and one of everything.
fn yard() -> Level {
    let mut level = Level::new();
    let floor = block("turf", vec3(10.0, 10.0, 1.0));
    level.spawn("floor", Object::scenery(floor).at(Vec3::NEG_Z));
    let wooden = Object::scenery(block("wood", Vec3::ONE)).at(Vec3::Z * 2.0);
    let piece = level.spawn("crate", wooden);
    level.add_body(piece, &moving()).unwrap();
    level.make_solid_except(&["water"]).unwrap();
    level.add_light("lamp", Light::at(Vec3::Z * 3.0));
    let region = Region::Ball { radius: 1.0 };
    level.add_zone("corner", Zone::at(Transform::default(), region));
    let area = Area::around(Vec2::ZERO, Vec2::ONE);
    let (level_at, swell) = (0.5, 0.0);
    let pond = Water {
        area,
        level: level_at,
        swell,
    };
    level.add_water("pond", pond);
    level.add_marker(marker("start", Vec3::X));
    level.add_swarm(level.roots_on("turf", 1.0, 3), Moss);
    level
}

fn moving() -> Body {
    let shape = Shape::Hull;
    let kilograms = 20.0;
    Body::Moving { shape, kilograms }
}

fn world() -> World {
    let mut world = World::default();
    world.materials.add("turf", Plain);
    world.materials.add("wood", Plain);
    world
}

/// How many objects, models, lights, swarms and levels there are.
fn counts(world: &World) -> [usize; 5] {
    [
        world.objects().len(),
        world.models().len(),
        world.lights().count(),
        world.swarms.iter().count(),
        world.levels.len(),
    ]
}

fn height_of(world: &World, level: LevelId, name: &str) -> Option<f32> {
    let object = world.object(world.level(level)?.object(name)?)?;
    Some(object.transform.position.z)
}

#[test]
fn a_level_arrives_whole_where_it_is_put() {
    let mut world = world();
    let id = world.add_level(&yard(), FAR).unwrap();
    assert_eq!(counts(&world), [2, 2, 1, 1, 1]);
    let view = world.level(id).unwrap();
    assert!(view.light("lamp").is_some() && view.water("pond").is_some());
    assert!(view.zone("corner").is_some() && view.zone("lamp").is_none());
    let start = view.marker("start").unwrap().transform.position;
    assert_eq!(start, FAR + Vec3::X);
    let floor = view.object("floor");
    // The floor can be stood on before the first update.
    let hit = world.cast_ray(FAR + vec3(3.0, 3.0, 5.0), Vec3::NEG_Z, 10.0);
    assert_eq!(hit.map(|hit| hit.object), floor);
    (0..120).for_each(|_| world.begin_tick(SECONDS));
    let rest = height_of(&world, id, "crate").unwrap();
    assert!((rest - FAR.z).abs() < 1.5 && rest < FAR.z + 2.0, "{rest}");
}

#[test]
fn a_level_leaves_nothing_behind() {
    let mut world = world();
    let level = yard();
    let first = world.add_level(&level, Vec3::ZERO).unwrap();
    let second = world.add_level(&level, FAR).unwrap();
    assert_eq!(counts(&world), [4, 4, 2, 2, 2]);
    world.remove_level(first);
    assert_eq!(counts(&world), [2, 2, 1, 1, 1]);
    assert!(world.level(first).is_none());
    assert!(world.level(second).unwrap().object("crate").is_some());
    world.begin_tick(SECONDS);
    let down = |from: Vec3| world.cast_ray(from + Vec3::Z * 9.0, Vec3::NEG_Z, 20.0);
    assert!(down(Vec3::ZERO).is_none() && down(FAR).is_some());
    world.remove_level(second);
    world.remove_level(second);
    assert_eq!(counts(&world), [0; 5]);
    assert_eq!(world.physics.zone_count(), 0);
}

#[test]
fn an_unknown_material_adds_nothing() {
    let mut world = World::default();
    world.materials.add("turf", Plain);
    let error = world.add_level(&yard(), Vec3::ZERO).unwrap_err();
    assert_eq!(error.name, "wood");
    assert_eq!(counts(&world), [0; 5]);
}

#[test]
fn what_is_added_to_a_level_goes_with_it() {
    let mut world = world();
    let id = world.add_level(&Level::new(), Vec3::ZERO).unwrap();
    let wood = block("wood", Vec3::ONE);
    let guest = world.add_to_level(id, |world| {
        let model = world.add_model(wood).unwrap();
        world.add_light(Light::at(Vec3::ZERO));
        world.add_level(&yard(), Vec3::ZERO).unwrap();
        world.swarms.add(Vec::<Root>::new(), Moss);
        world.spawn(Object::actor(model))
    });
    let own = world.add_light(Light::at(Vec3::ZERO));
    assert!(world.object(guest.unwrap()).is_some());
    assert_eq!(counts(&world), [3, 3, 3, 2, 2]);
    world.remove_level(id);
    assert_eq!(counts(&world), [0, 0, 1, 0, 0]);
    assert!(world.light_mut(own).is_some());
    assert_eq!(world.add_to_level(id, |_| panic!("not called")), None::<()>);
}

#[test]
fn a_level_that_removes_itself_takes_its_guests_along() {
    let mut world = world();
    let id = world.add_level(&yard(), Vec3::ZERO).unwrap();
    world.add_to_level(id, |world| {
        world.remove_level(id);
        world.add_light(Light::at(Vec3::ZERO));
    });
    assert_eq!(counts(&world), [0; 5]);
}

#[test]
fn a_view_finds_by_prefix_and_not_what_is_gone() {
    let mut level = yard();
    let wood = block("wood", Vec3::ONE);
    level.spawn("crate", Object::scenery(wood));
    let mut world = world();
    let id = world.add_level(&level, Vec3::ZERO).unwrap();
    let crates = world.level(id).unwrap().objects_named("crate");
    assert_eq!(crates.len(), 2);
    assert_eq!(
        world.level(id).unwrap().object("crate.001"),
        Some(crates[1])
    );
    world.despawn(crates[0]);
    assert_eq!(world.level(id).unwrap().objects_named("crate"), [crates[1]]);
    assert_eq!(world.level(id).unwrap().object("crate"), None);
}

#[test]
fn a_clone_is_a_level_of_its_own() {
    let level = yard();
    let mut other = level.clone();
    other.despawn(other.piece("crate").unwrap());
    assert!(level.piece("crate").is_some() && other.piece("crate").is_none());
    let mut other = level.clone();
    let before = other.piece("crate").unwrap();
    let place = Object::scenery(block("wood", Vec3::ONE));
    let after: PieceId = other.spawn("crate", place);
    assert_ne!(before, after);
    assert_eq!(level.piece("crate.001"), None);
}

#[test]
fn the_ground_is_made_of_one_material() {
    let mut level = yard();
    let at = vec2(3.0, 1.0);
    let near = |ground: Option<Vec3>, height: f32| {
        ground.is_some_and(|ground| (ground - at.extend(height)).length() < 1e-4)
    };
    assert!(near(level.ground_at("turf", at), 0.0));
    let tree = Object::scenery(block("wood", vec3(2.0, 2.0, 5.0)));
    level.spawn("tree", tree.at(at.extend(0.0)));
    assert!(near(level.ground_at("turf", at), 0.0));
    let hill = Object::scenery(block("turf", vec3(2.0, 2.0, 1.5)));
    let hill = level.spawn("hill", hill.at(at.extend(0.0)));
    assert!(near(level.ground_at("turf", at), 1.5));
    level.despawn(hill);
    assert!(near(level.ground_at("turf", at), 0.0));
    assert_eq!(level.ground_at("turf", vec2(8.0, 0.0)), None);
    assert_eq!(level.ground_at("sand", at), None);
}

#[test]
fn roots_grow_on_the_top_and_sides_of_a_material() {
    let level = yard();
    let roots = level.roots_on("turf", 2.0, 7);
    // Twice 10 by 10 and four times 10 by 1, at two to a square metre.
    assert!((420..540).contains(&roots.len()), "{}", roots.len());
    assert_eq!(roots, level.roots_on("turf", 2.0, 7));
    assert!(level.roots_on("sand", 2.0, 7).is_empty());
}

#[test]
fn a_body_needs_an_object_that_is_there() {
    let mut level = yard();
    let piece = level.piece("crate").unwrap();
    level.despawn(piece);
    let error = level.add_body(piece, &moving());
    assert_eq!(error, Err(BodyError::UnknownObject));
}

/// Moves the crate onto the far corner of the floor, and removes the post.
fn yard_after_a_visit(world: &mut World, level: &Level) -> LevelMemory {
    let id = world.add_level(level, FAR).unwrap();
    let view = world.level(id).unwrap();
    assert_eq!(view.memory(), LevelMemory::default());
    let (chest, post) = (view.object("crate"), view.object("post"));
    world.object_mut(chest.unwrap()).unwrap().transform.position = FAR + CORNER;
    world.despawn(post.unwrap());
    let memory = world.level(id).unwrap().memory();
    world.remove_level(id);
    memory
}

const CORNER: Vec3 = vec3(4.0, 4.0, 0.0);

/// A yard with something that never moves by itself.
fn yard_with_a_post() -> Level {
    let mut level = yard();
    let post = Object::scenery(block("wood", vec3(0.2, 0.2, 2.0)));
    level.spawn("post", post.at(vec3(-4.0, -4.0, 0.0)));
    level.make_solid_except(&[]).unwrap();
    level
}

#[test]
fn a_level_comes_back_as_it_was_left() {
    let mut world = world();
    let level = yard_with_a_post();
    let memory = yard_after_a_visit(&mut world, &level);
    // Somewhere else, because places count from the level's centre.
    let id = world.add_level(&level, Vec3::ZERO).unwrap();
    world.recall(id, &memory);
    let view = world.level(id).unwrap();
    assert_eq!(view.memory(), memory);
    assert!(view.object("post").is_none() && view.object("floor").is_some());
    let chest = view.object("crate");
    let place = world.object(chest.unwrap()).unwrap().transform.position;
    assert!((place - CORNER).length() < 1e-4, "{place}");
    // Rays find it there, and no longer where the level had it.
    let down = |at: Vec3| world.cast_ray(at + Vec3::Z * 5.0, Vec3::NEG_Z, 9.0);
    assert_eq!(down(CORNER).map(|hit| hit.object), chest);
    assert_eq!(down(Vec3::ZERO).map(|hit| hit.object), view.object("floor"));
    (0..60).for_each(|_| world.begin_tick(SECONDS));
    let place = world.object(chest.unwrap()).unwrap().transform.position;
    assert!((place - CORNER).length() < 0.02, "{place}");
}

#[test]
fn a_memory_survives_saving_and_more_visits() {
    let mut world = world();
    let level = yard_with_a_post();
    let memory = yard_after_a_visit(&mut world, &level);
    let saved = serde_json::to_string(&memory).unwrap();
    let memory: LevelMemory = serde_json::from_str(&saved).unwrap();
    for _ in 0..3 {
        let id = world.add_level(&level, FAR).unwrap();
        world.recall(id, &memory);
        assert_eq!(world.level(id).unwrap().memory(), memory);
        world.remove_level(id);
    }
}

#[test]
fn a_memory_ignores_what_it_does_not_know() {
    let mut world = world();
    let memory = yard_after_a_visit(&mut world, &yard_with_a_post());
    let mut level = yard();
    level.despawn(level.piece("crate").unwrap());
    let id = world.add_level(&level, Vec3::ZERO).unwrap();
    world.recall(id, &memory);
    assert_eq!(world.level(id).unwrap().memory(), LevelMemory::default());
    let guest = world.add_to_level(id, |world| {
        let model = world.add_model(block("wood", Vec3::ONE)).unwrap();
        world.spawn(Object::actor(model))
    });
    world.despawn(guest.unwrap());
    assert_eq!(world.level(id).unwrap().memory(), LevelMemory::default());
    world.remove_level(id);
    world.recall(id, &memory);
    assert_eq!(counts(&world), [0; 5]);
}

/// 16 km out both ways, where positions are rounded to 1 or 2 mm.
const FURTHEST: Vec3 = vec3(16_000.0, -16_000.0, 0.0);

/// Where things in a level are, counted from the level's centre, after each update.
fn played(
    level: &Level,
    at: Vec3,
    name: &str,
    updates: u32,
    each: fn(&mut World, ObjectId),
) -> Vec<Vec3> {
    let mut world = world();
    let id = world.add_level(level, at).unwrap();
    let object = world.level(id).unwrap().object(name).unwrap();
    let places = (0..updates).map(|_| {
        each(&mut world, object);
        world.begin_tick(SECONDS);
        world.object(object).unwrap().transform.position - at
    });
    places.collect()
}

#[test]
fn stacked_crates_come_to_rest_16_km_out() {
    let mut level = yard();
    let wood = block("wood", Vec3::ONE);
    let upper = level.spawn("upper", Object::actor(wood).at(Vec3::Z * 3.2));
    level.add_body(upper, &moving()).unwrap();
    let ends = [Vec3::ZERO, FURTHEST].map(|at| {
        let places = played(&level, at, "upper", 300, |_, _| {});
        let last = places[240..].iter();
        let moved = last.map(|place| place.distance(places[299]));
        assert!(moved.fold(0.0, f32::max) < 0.003, "{at}: {places:?}");
        places[299]
    });
    assert!((ends[1] - ends[0]).length() < 0.02, "{ends:?}");
}

#[test]
fn a_character_walks_evenly_16_km_out() {
    let mut level = yard();
    let wood = block("wood", vec3(0.5, 0.5, 1.8));
    let walker = level.spawn("walker", Object::actor(wood).at(Vec3::X * 2.0));
    let (radius, height) = (0.3, 1.8);
    let stature = Body::Character(Capsule { radius, height });
    level.add_body(walker, &stature).unwrap();
    let places = played(&level, FURTHEST, "walker", 120, |world, id| {
        world.walk(id, vec2(0.0, 1.5));
    });
    assert!(places.iter().all(|place| place.z.abs() < 0.003));
    // Each step is rounded to whole millimetres, which changes the speed a little.
    let wanted = 1.5 * SECONDS;
    let steps = places.windows(2).map(|pair| pair[1].y - pair[0].y);
    let off = steps.map(|step| (step - wanted).abs()).fold(0.0, f32::max);
    assert!(off < 0.03 * wanted, "{off}");
}
