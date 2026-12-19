mod floating;
mod hits;
mod jumps;
mod zones;

use glam::{Vec2, Vec3, vec2, vec3};

use super::{Body, BodyError, Capsule, Footing, Shape};
use crate::asset::{Model, Part, Vertex};
use crate::material::{Material, Shader};
use crate::scene::{Object, ObjectId, World};
use crate::{Settings, shader};

const SECONDS: f32 = 1.0 / 60.0;
const SOLID: Body = Body::Solid { passable: &[] };
const PERSON: Body = Body::Character(Capsule {
    radius: 0.3,
    height: 1.8,
});

#[derive(Settings)]
struct Stone;

impl Material for Stone {
    const SHADER: Shader = shader!("tests/shaders/checks.wgsl");
}

/// A box that stands on its origin.
fn block(size: Vec3) -> Model {
    let corner = |index: u32| {
        let side = |bit: u32| ((index >> bit) & 1) as f32;
        vec3(side(0) - 0.5, side(1) - 0.5, side(2)) * size
    };
    let vertices = (0..8).map(|index| Vertex {
        position: corner(index),
        ..Vertex::default()
    });
    let part = Part {
        material: "stone".to_owned(),
        texture: None,
        vertices: vertices.collect(),
        indices: vec![
            0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0,
            4, 2, 2, 4, 6, 1, 3, 5, 3, 7, 5,
        ],
    };
    Model::new(vec![part], None).unwrap()
}

fn add(world: &mut World, size: Vec3, at: Vec3, body: &Body) -> ObjectId {
    world.materials.add("stone", Stone);
    let model = world.add_model(block(size)).unwrap();
    let object = world.spawn(Object::actor(model).at(at));
    world.add_body(object, body).unwrap();
    object
}

fn world_with_floor() -> World {
    let mut world = World::default();
    let size = vec3(40.0, 40.0, 1.0);
    add(&mut world, size, Vec3::NEG_Z, &SOLID);
    world
}

fn person(world: &mut World, at: Vec3) -> ObjectId {
    add(world, vec3(0.6, 0.6, 1.8), at, &PERSON)
}

fn crate_of(kilograms: f32) -> Body {
    let shape = Shape::Hull;
    Body::Moving { shape, kilograms }
}

fn position(world: &World, id: ObjectId) -> Vec3 {
    world.object(id).unwrap().transform.position
}

fn wait(world: &mut World, seconds: f32) {
    let ticks = (seconds / SECONDS) as u32;
    (0..ticks).for_each(|_| world.begin_tick(SECONDS));
}

/// Where a person ends up, and on what.
fn walk(
    world: &mut World,
    id: ObjectId,
    velocity: Vec2,
    seconds: f32,
) -> Option<(Vec3, Footing)> {
    let ticks = (seconds / SECONDS) as u32;
    let footing = (0..ticks)
        .map(|_| {
            world.begin_tick(SECONDS);
            world.walk(id, velocity)
        })
        .last()??;
    Some((position(world, id), footing))
}

#[test]
fn a_crate_falls_onto_the_floor_and_rests() {
    let mut world = world_with_floor();
    let crate_id = add(&mut world, Vec3::ONE, Vec3::Z * 3.0, &crate_of(20.0));
    wait(&mut world, 3.0);
    let rest = position(&world, crate_id);
    assert!(rest.length() < 0.05, "{rest}");
    assert!(world.velocity(crate_id).unwrap().length() < 0.01);
}

#[test]
fn landing_is_a_touch() {
    let mut world = world_with_floor();
    let crate_id = add(&mut world, Vec3::ONE, Vec3::Z, &crate_of(20.0));
    let touched = (0..120).any(|_| {
        world.begin_tick(SECONDS);
        let mut touches = world.touches().iter();
        touches.any(|touch| touch.other(crate_id).is_some())
    });
    assert!(touched);
}

#[test]
fn a_person_falls_and_then_stands() {
    let mut world = world_with_floor();
    let id = person(&mut world, Vec3::Z * 2.0);
    let (_, footing) = walk(&mut world, id, Vec2::ZERO, 0.2).unwrap();
    assert_eq!(footing, Footing::Air);
    let (feet, footing) = walk(&mut world, id, Vec2::ZERO, 2.0).unwrap();
    assert_eq!(footing, Footing::Ground);
    assert!(feet.length() < 0.03, "{feet}");
}

#[test]
fn a_person_walks_at_the_speed_asked_for_without_a_hitch() {
    let mut world = world_with_floor();
    let id = person(&mut world, Vec3::ZERO);
    walk(&mut world, id, Vec2::ZERO, 0.5).unwrap();
    let slowest = (0..300)
        .map(|_| {
            let before = position(&world, id);
            world.begin_tick(SECONDS);
            world.walk(id, vec2(2.0, 1.0)).unwrap();
            position(&world, id).distance(before) / SECONDS
        })
        .fold(f32::INFINITY, f32::min);
    assert!(slowest > 0.95 * vec2(2.0, 1.0).length(), "{slowest}");
}

#[test]
fn a_wall_stops_a_person_and_lets_them_slide_along_it() {
    let mut world = world_with_floor();
    let wall = vec3(0.5, 20.0, 3.0);
    add(&mut world, wall, vec3(2.0, 0.0, 0.0), &SOLID);
    let id = person(&mut world, Vec3::ZERO);
    let (feet, _) = walk(&mut world, id, vec2(2.0, 2.0), 2.0).unwrap();
    assert!((1.3..1.46).contains(&feet.x), "{feet}");
    assert!(feet.y > 3.0, "{feet}");
}

#[test]
fn a_person_climbs_a_low_step_but_not_a_table() {
    let climbed = |height: f32| {
        let mut world = world_with_floor();
        let step = vec3(4.0, 4.0, height);
        add(&mut world, step, vec3(3.0, 0.0, 0.0), &SOLID);
        let id = person(&mut world, Vec3::ZERO);
        walk(&mut world, id, vec2(2.0, 0.0), 1.5).unwrap().0
    };
    let (step, table) = (climbed(0.3), climbed(0.9));
    assert!((step.z - 0.3).abs() < 0.05, "{step}");
    assert!(table.z < 0.05 && table.x < 0.8, "{table}");
}

#[test]
fn a_person_pushes_a_light_crate() {
    let mut world = world_with_floor();
    let at = vec3(1.2, 0.0, 0.0);
    let crate_id = add(&mut world, Vec3::splat(0.8), at, &crate_of(15.0));
    let id = person(&mut world, Vec3::ZERO);
    walk(&mut world, id, vec2(2.0, 0.0), 2.0).unwrap();
    assert!(position(&world, crate_id).x > 1.7);
}

#[test]
fn an_object_the_game_moves_takes_its_body_along() {
    let mut world = world_with_floor();
    let gate = add(&mut world, Vec3::ONE, Vec3::ZERO, &SOLID);
    wait(&mut world, 0.1);
    world.object_mut(gate).unwrap().transform.position.x = 5.0;
    wait(&mut world, 0.1);
    let hit = |x| {
        world
            .cast_ray(vec3(x, 0.0, 5.0), Vec3::NEG_Z, 10.0)
            .unwrap()
    };
    assert_eq!(hit(5.0).object, gate);
    assert!((hit(5.0).position.z - 1.0).abs() < 1e-3);
    assert_ne!(hit(0.0).object, gate);
}

#[test]
fn a_ray_finds_a_new_body_at_once_and_a_removed_one_no_more() {
    let mut world = World::default();
    let down = |world: &World| world.cast_ray(Vec3::Z * 5.0, Vec3::NEG_Z, 10.0);
    let id = add(&mut world, Vec3::ONE, Vec3::ZERO, &SOLID);
    assert_eq!(down(&world).map(|hit| hit.object), Some(id));
    world.despawn(id);
    assert_eq!(down(&world), None);
}

#[test]
fn a_despawned_object_blocks_nothing() {
    let mut world = World::default();
    let id = add(&mut world, Vec3::ONE, Vec3::ZERO, &SOLID);
    wait(&mut world, 0.1);
    assert!(world.cast_ray(Vec3::Z * 5.0, Vec3::NEG_Z, 10.0).is_some());
    world.despawn(id);
    wait(&mut world, 0.1);
    assert!(world.cast_ray(Vec3::Z * 5.0, Vec3::NEG_Z, 10.0).is_none());
    assert_eq!(world.add_body(id, &SOLID), Err(BodyError::UnknownObject));
}

#[test]
fn passable_materials_stop_nothing() {
    let mut world = World::default();
    let passable = &["stone"];
    let ghost = Body::Solid { passable };
    add(&mut world, Vec3::ONE, Vec3::ZERO, &ghost);
    wait(&mut world, 0.1);
    assert!(world.cast_ray(Vec3::Z * 5.0, Vec3::NEG_Z, 10.0).is_none());
}

#[test]
fn only_characters_walk() {
    let mut world = world_with_floor();
    let wall = add(&mut world, Vec3::ONE, Vec3::ZERO, &SOLID);
    wait(&mut world, 0.1);
    assert_eq!(world.walk(wall, Vec2::X), None);
}
