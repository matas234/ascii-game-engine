//! Worlds of boxes that fall, walk, jump and float. Nothing is drawn.

mod far_out;
mod floating;
mod hits;
mod jumps;
mod zones;

use std::time::Duration;

use bevy::animation::AnimationPlugin;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::query::QuerySingleError;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::time::{Real, TimeUpdateStrategy};
use bevy::transform::TransformPlugin;
use bevy_rapier3d::prelude::*;
use glyphs::GlyphMaterial;

use crate::{Body, Bodyless, Character, Footing, GlyphPhysicsPlugin, Shape, Walk};

const SECONDS: f32 = 1.0 / 60.0;
const SOLID: Body = Body::Solid { passable: &[] };
const PERSON: Character = Character {
    radius: 0.3,
    height: 1.8,
};

/// An app without a window or a renderer, in which every update is a fixed one.
fn empty_world() -> App {
    let mut app = App::new();
    let fixed = Time::<Fixed>::from_hz(60.0);
    app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default()))
        .add_plugins(AnimationPlugin)
        .init_asset::<Mesh>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(fixed.timestep()))
        .insert_resource(fixed)
        .add_plugins(GlyphPhysicsPlugin);
    app.finish();
    app.cleanup();
    // Bevy takes no time to have passed before the first time it is told.
    app.world_mut()
        .resource_mut::<Time<Real>>()
        .update_with_duration(Duration::ZERO);
    app
}

fn world_with_floor() -> App {
    let mut app = empty_world();
    let size = vec3(40.0, 40.0, 1.0);
    add(&mut app, size, Vec3::NEG_Z, SOLID);
    app
}

fn mesh_of(corners: Vec<Vec3>, triangles: Vec<u32>) -> Mesh {
    let usage = RenderAssetUsages::default();
    Mesh::new(PrimitiveTopology::TriangleList, usage)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
        .with_inserted_indices(Indices::U32(triangles))
}

/// A box that stands on its origin.
fn block(size: Vec3) -> Mesh {
    let corner = |index: u32| {
        let side = |bit: u32| ((index >> bit) & 1) as f32;
        vec3(side(0) - 0.5, side(1) - 0.5, side(2)) * size
    };
    let triangles = vec![
        0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4,
        2, 2, 4, 6, 1, 3, 5, 3, 7, 5,
    ];
    mesh_of((0..8).map(corner).collect(), triangles)
}

fn add_mesh(app: &mut App, mesh: Mesh, at: Vec3, body: impl Bundle) -> Entity {
    let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(mesh);
    let stone = GlyphMaterial("stone".to_owned());
    let place = Transform::from_translation(at);
    app.world_mut()
        .spawn((Mesh3d(mesh), stone, place, body))
        .id()
}

fn add(app: &mut App, size: Vec3, at: Vec3, body: impl Bundle) -> Entity {
    add_mesh(app, block(size), at, body)
}

fn person(app: &mut App, at: Vec3) -> Entity {
    add(app, vec3(0.6, 0.6, 1.8), at, PERSON)
}

fn crate_of(kilograms: f32) -> Body {
    let shape = Shape::Hull;
    Body::Moving { shape, kilograms }
}

fn get<C: Component>(app: &App, entity: Entity) -> &C {
    app.world().get(entity).unwrap()
}

fn position(app: &App, entity: Entity) -> Vec3 {
    get::<Transform>(app, entity).translation
}

fn footing(app: &App, person: Entity) -> Footing {
    get::<Walk>(app, person).footing()
}

fn steer(app: &mut App, person: Entity, velocity: Vec2) {
    app.world_mut().get_mut::<Walk>(person).unwrap().velocity = velocity;
}

fn try_jump(app: &mut App, person: Entity, height: f32) -> bool {
    app.world_mut()
        .get_mut::<Walk>(person)
        .unwrap()
        .jump(height)
}

fn wait(app: &mut App, seconds: f32) {
    let ticks = (seconds / SECONDS) as u32;
    (0..ticks).for_each(|_| app.update());
}

/// Where a person ends up, and on what.
fn walk(
    app: &mut App,
    person: Entity,
    velocity: Vec2,
    seconds: f32,
) -> (Vec3, Footing) {
    steer(app, person, velocity);
    wait(app, seconds);
    (position(app, person), footing(app, person))
}

/// What a ray hits first, and where.
fn cast_ray(
    app: &mut App,
    from: Vec3,
    direction: Vec3,
) -> Result<Option<(Entity, Vec3)>, QuerySingleError> {
    type Context = (
        &'static RapierContextSimulation,
        &'static RapierContextColliders,
        &'static RapierContextJoints,
        &'static RapierRigidBodySet,
    );
    let mut contexts = app.world_mut().query::<Context>();
    let (simulation, colliders, joints, rigidbody_set) =
        contexts.single(app.world())?;
    let rapier = RapierContext {
        simulation,
        colliders,
        joints,
        rigidbody_set,
    };
    let all = QueryFilter::default();
    let hit = rapier.cast_ray(from, direction, 10.0, true, all);
    Ok(hit.map(|(entity, distance)| (entity, from + direction * distance)))
}

fn cast_down(app: &mut App, from: Vec3) -> Option<(Entity, Vec3)> {
    cast_ray(app, from, Vec3::NEG_Z).unwrap()
}

#[test]
fn a_crate_falls_onto_the_floor_and_rests() {
    let mut app = world_with_floor();
    let crate_id = add(&mut app, Vec3::ONE, Vec3::Z * 3.0, crate_of(20.0));
    app.world_mut()
        .entity_mut(crate_id)
        .insert(Velocity::default());
    wait(&mut app, 3.0);
    let rest = position(&app, crate_id);
    assert!(rest.length() < 0.05, "{rest}");
    assert!(get::<Velocity>(&app, crate_id).linear.length() < 0.01);
}

#[test]
fn landing_is_a_touch() {
    let mut app = world_with_floor();
    let crate_id = add(&mut app, Vec3::ONE, Vec3::Z, crate_of(20.0));
    let touched = (0..120).any(|_| {
        app.update();
        let mut events = app.world_mut().resource_mut::<Messages<CollisionEvent>>();
        events.drain().any(|event| match event {
            CollisionEvent::Started(first, second, _) => {
                [first, second].contains(&crate_id)
            }
            CollisionEvent::Stopped(..) => false,
        })
    });
    assert!(touched);
}

#[test]
fn a_person_falls_and_then_stands() {
    let mut app = world_with_floor();
    let person = person(&mut app, Vec3::Z * 2.0);
    let (_, footing) = walk(&mut app, person, Vec2::ZERO, 0.2);
    assert_eq!(footing, Footing::Air);
    let (feet, footing) = walk(&mut app, person, Vec2::ZERO, 2.0);
    assert_eq!(footing, Footing::Ground);
    assert!(feet.length() < 0.03, "{feet}");
}

#[test]
fn a_person_walks_at_the_speed_asked_for_without_a_hitch() {
    let mut app = world_with_floor();
    let person = person(&mut app, Vec3::ZERO);
    walk(&mut app, person, Vec2::ZERO, 0.5);
    steer(&mut app, person, vec2(2.0, 1.0));
    let slowest = (0..300)
        .map(|_| {
            let before = position(&app, person);
            app.update();
            position(&app, person).distance(before) / SECONDS
        })
        .fold(f32::INFINITY, f32::min);
    assert!(slowest > 0.95 * vec2(2.0, 1.0).length(), "{slowest}");
}

#[test]
fn a_wall_stops_a_person_and_lets_them_slide_along_it() {
    let mut app = world_with_floor();
    let wall = vec3(0.5, 20.0, 3.0);
    add(&mut app, wall, vec3(2.0, 0.0, 0.0), SOLID);
    let person = person(&mut app, Vec3::ZERO);
    let (feet, _) = walk(&mut app, person, vec2(2.0, 2.0), 2.0);
    assert!((1.3..1.46).contains(&feet.x), "{feet}");
    assert!(feet.y > 3.0, "{feet}");
}

#[test]
fn a_person_climbs_a_low_step_but_not_a_table() {
    let climbed = |height: f32| {
        let mut app = world_with_floor();
        let step = vec3(4.0, 4.0, height);
        add(&mut app, step, vec3(3.0, 0.0, 0.0), SOLID);
        let person = person(&mut app, Vec3::ZERO);
        walk(&mut app, person, vec2(2.0, 0.0), 1.5).0
    };
    let (step, table) = (climbed(0.3), climbed(0.9));
    assert!((step.z - 0.3).abs() < 0.05, "{step}");
    assert!(table.z < 0.05 && table.x < 0.8, "{table}");
}

#[test]
fn a_person_pushes_a_light_crate() {
    let mut app = world_with_floor();
    let at = vec3(1.2, 0.0, 0.0);
    let crate_id = add(&mut app, Vec3::splat(0.8), at, crate_of(15.0));
    let person = person(&mut app, Vec3::ZERO);
    walk(&mut app, person, vec2(2.0, 0.0), 2.0);
    assert!(position(&app, crate_id).x > 1.7);
}

#[test]
fn a_person_also_pushes_what_has_a_velocity_to_read() {
    let pushed = |extra: fn(&mut EntityWorldMut)| {
        let mut app = world_with_floor();
        let at = vec3(1.2, 0.0, 0.0);
        let crate_id = add(&mut app, Vec3::splat(0.8), at, crate_of(50.0));
        extra(&mut app.world_mut().entity_mut(crate_id));
        let person = person(&mut app, Vec3::ZERO);
        walk(&mut app, person, vec2(2.0, 0.0), 2.0);
        position(&app, crate_id).x - at.x
    };
    let plain = pushed(|_| {});
    let readable = pushed(|thing| {
        thing.insert(Velocity::default());
    });
    assert!(plain > 0.3, "{plain}");
    assert!((plain - readable).abs() < 0.01, "{plain} {readable}");
}

#[test]
fn a_velocity_the_game_sets_moves_a_thing_beside_a_person() {
    let mut app = world_with_floor();
    let at = vec3(3.0, 0.0, 0.0);
    let crate_id = add(&mut app, Vec3::splat(0.8), at, crate_of(15.0));
    person(&mut app, Vec3::ZERO);
    wait(&mut app, 0.1);
    app.add_systems(
        FixedUpdate,
        move |mut commands: Commands, mut done: Local<bool>| {
            if !std::mem::replace(&mut *done, true) {
                let launch = Velocity::linear(vec3(0.0, 0.0, 5.0));
                commands.entity(crate_id).insert(launch);
            }
        },
    );
    wait(&mut app, 0.2);
    assert!(position(&app, crate_id).z > 0.5);
}

#[test]
fn a_thing_the_game_moves_takes_its_body_along() {
    let mut app = world_with_floor();
    let gate = add(&mut app, Vec3::ONE, Vec3::ZERO, SOLID);
    wait(&mut app, 0.1);
    let place = Transform::from_xyz(5.0, 0.0, 0.0);
    app.world_mut().entity_mut(gate).insert(place);
    wait(&mut app, 0.1);
    let (hit, at) = cast_down(&mut app, vec3(5.0, 0.0, 5.0)).unwrap();
    assert_eq!(hit, gate);
    assert!((at.z - 1.0).abs() < 1e-3);
    assert_ne!(cast_down(&mut app, Vec3::Z * 5.0).unwrap().0, gate);
}

#[test]
fn a_ray_finds_a_body_from_the_next_update_until_it_is_gone() {
    let mut app = empty_world();
    let block = add(&mut app, Vec3::ONE, Vec3::ZERO, SOLID);
    app.update();
    let found = cast_down(&mut app, Vec3::Z * 5.0);
    assert_eq!(found.map(|(hit, _)| hit), Some(block));
    app.world_mut().despawn(block);
    app.update();
    assert_eq!(cast_down(&mut app, Vec3::Z * 5.0), None);
}

#[test]
fn passable_materials_stop_nothing() {
    let mut app = empty_world();
    let passable = &["stone"];
    add(&mut app, Vec3::ONE, Vec3::ZERO, Body::Solid { passable });
    wait(&mut app, 0.1);
    assert_eq!(cast_down(&mut app, Vec3::Z * 5.0), None);
}

#[test]
fn a_mesh_that_is_too_flat_to_fall_is_marked() {
    let mut app = empty_world();
    let line = mesh_of(vec![Vec3::ZERO; 3], vec![0, 1, 2]);
    let flat = add_mesh(&mut app, line, Vec3::ZERO, crate_of(1.0));
    app.update();
    assert!(app.world().get::<Bodyless>(flat).is_some());
}

#[test]
fn a_person_who_is_put_elsewhere_leaves_what_they_touched() {
    let mut app = world_with_floor();
    // A millimetre from the person, as if it had slid there.
    let at = vec3(0.801, 0.0, 0.0);
    let crate_id = add(&mut app, Vec3::ONE, at, crate_of(15.0));
    let person = person(&mut app, Vec3::ZERO);
    wait(&mut app, 0.5);
    let beyond = Transform::from_xyz(5.0, 0.0, 0.0);
    app.world_mut().entity_mut(person).insert(beyond);
    wait(&mut app, 1.0);
    assert_eq!(position(&app, person).x, 5.0);
    assert!(position(&app, crate_id).distance(at) < 0.05);
}

#[test]
fn the_game_sees_where_things_are_after_the_step() {
    #[derive(Default, Resource)]
    struct Seen(Vec3);

    let mut app = world_with_floor();
    let look = |crates: Query<&Transform, With<RigidBody>>, mut seen: ResMut<Seen>| {
        seen.0 = crates.iter().map(|place| place.translation).sum();
    };
    app.init_resource::<Seen>().add_systems(FixedUpdate, look);
    let crate_id = add(&mut app, Vec3::ONE, Vec3::Z * 3.0, crate_of(20.0));
    for _ in 0..20 {
        app.update();
        let seen = app.world().resource::<Seen>().0;
        assert_eq!(seen, position(&app, crate_id));
    }
    assert!(position(&app, crate_id).z < 2.9);
}
