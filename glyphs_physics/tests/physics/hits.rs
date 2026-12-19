use std::f32::consts::FRAC_PI_2;

use bevy::animation::{AnimatedBy, AnimationTargetId, animated_field};
use bevy::ecs::system::RunSystemOnce;
use bevy::transform::helper::TransformHelper;
use glyphs::scene::GlyphLight;
use glyphs::{JointError, Joints};
use glyphs_physics::{Region, Way, Zone};

use super::zones::{crossings, inside};
use super::*;

const FIST: Zone = Zone {
    region: Region::Ball { radius: 0.2 },
    notices_solids: false,
};

struct Boxer {
    entity: Entity,
    hand: Entity,
    punch: AnimationNodeIndex,
}

/// The hand reaches from one metre to three in one second.
fn punch(hand: AnimationTargetId) -> AnimationClip {
    let reach = [(0.0, Vec3::X), (1.0, Vec3::X * 3.0)];
    let curve = AnimatableKeyframeCurve::new(reach).unwrap();
    let mut clip = AnimationClip::default();
    let field = animated_field!(Transform::translation);
    clip.add_curve_to_target(hand, AnimatableCurve::new(field, curve));
    clip
}

/// Someone at the origin with an arm one metre up.
fn boxer(app: &mut App) -> Boxer {
    let entity = person(app, Vec3::ZERO);
    let name = Name::new("hand");
    let target = AnimationTargetId::from_name(&name);
    let world = app.world_mut();
    let mut clips = world.resource_mut::<Assets<AnimationClip>>();
    let (graph, punch) = AnimationGraph::from_clip(clips.add(punch(target)));
    let graph = world.resource_mut::<Assets<AnimationGraph>>().add(graph);
    let player = (AnimationPlayer::default(), AnimationGraphHandle(graph));
    world.entity_mut(entity).insert(player);
    let up = Transform::from_translation(Vec3::Z);
    let shoulder = (Name::new("shoulder"), up, ChildOf(entity));
    let shoulder = world.spawn(shoulder).id();
    let out = Transform::from_translation(Vec3::X);
    let animated = (target, AnimatedBy(entity));
    let hand = world.spawn((name, out, animated, ChildOf(shoulder))).id();
    Boxer {
        entity,
        hand,
        punch,
    }
}

impl Boxer {
    fn punch(&self, app: &mut App) {
        let world = app.world_mut();
        let mut player = world.get_mut::<AnimationPlayer>(self.entity).unwrap();
        player.start(self.punch);
    }
}

fn joint(
    app: &mut App,
    thing: Entity,
    name: &'static str,
) -> Result<Entity, JointError> {
    let find = move |joints: Joints| joints.find(thing, name);
    app.world_mut().run_system_once(find).unwrap()
}

fn place_in_world(app: &mut App, entity: Entity) -> Option<Vec3> {
    let find = move |places: TransformHelper| {
        let place = places.compute_global_transform(entity).ok()?;
        Some(place.translation())
    };
    app.world_mut().run_system_once(find).unwrap()
}

fn add_zone(app: &mut App, joint: Entity, zone: Zone) -> Entity {
    app.world_mut().spawn((zone, ChildOf(joint))).id()
}

/// The share of a second until something goes into a zone, if it does within two.
fn seconds_until_hit(app: &mut App, zone: Entity) -> Option<(f32, Entity)> {
    (1..=120).find_map(|tick| {
        app.update();
        let mut crossings = crossings(app).into_iter();
        let hit = crossings.find(|hit| hit.zone == zone && hit.way == Way::In)?;
        Some((tick as f32 * SECONDS, hit.thing))
    })
}

#[test]
fn a_punch_lands_when_the_hand_gets_there() {
    let mut app = world_with_floor();
    let boxer = boxer(&mut app);
    let at = Vec3::X * 2.7;
    let crate_id = add(&mut app, vec3(1.0, 1.0, 2.0), at, crate_of(50.0));
    let fist = add_zone(&mut app, boxer.hand, FIST);
    assert_eq!(seconds_until_hit(&mut app, fist), None);
    boxer.punch(&mut app);
    // The crate begins at 2.2 metres, and the fist is 0.2 wide.
    let (seconds, thing) = seconds_until_hit(&mut app, fist).unwrap();
    assert!((seconds - 0.5).abs() < 0.04, "{seconds}");
    assert_eq!(thing, crate_id);
}

#[test]
fn a_hit_shape_turns_with_its_thing_and_can_be_shifted() {
    let mut app = world_with_floor();
    let boxer = boxer(&mut app);
    let east = Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_2));
    app.world_mut().entity_mut(boxer.entity).insert(east);
    let at = vec3(1.0, 1.0, 0.0);
    let crate_id = add(&mut app, Vec3::ONE, at, crate_of(50.0));
    let zone = add_zone(&mut app, boxer.hand, FIST);
    let shift = Transform::from_translation(Vec3::NEG_Y);
    app.world_mut().entity_mut(zone).insert(shift);
    app.update();
    assert_eq!(inside(&app, zone), [crate_id]);
}

#[test]
fn only_some_hit_shapes_notice_walls() {
    let mut app = world_with_floor();
    let boxer = boxer(&mut app);
    let wall = add(&mut app, vec3(0.3, 4.0, 4.0), Vec3::X, SOLID);
    let soft = add_zone(&mut app, boxer.hand, FIST);
    let hard = add_zone(&mut app, boxer.hand, FIST.noticing_solids());
    app.update();
    assert_eq!(inside(&app, soft), []);
    assert_eq!(inside(&app, hard), [wall]);
}

#[test]
fn nobody_hits_themselves_or_hits_once_gone() {
    let mut app = world_with_floor();
    let boxer = boxer(&mut app);
    let shoulder = joint(&mut app, boxer.entity, "shoulder").unwrap();
    let chest = add_zone(&mut app, shoulder, FIST.noticing_solids());
    app.update();
    assert_eq!(inside(&app, chest), []);
    let other = person(&mut app, Vec3::ZERO);
    app.update();
    assert_eq!(inside(&app, chest), [other]);
    app.world_mut().despawn(boxer.entity);
    crossings(&mut app);
    app.update();
    assert_eq!(crossings(&mut app), []);
    assert_eq!(place_in_world(&mut app, shoulder), None);
}

#[test]
fn zones_and_lights_on_a_joint_go_with_their_thing() {
    let mut app = world_with_floor();
    let boxer = boxer(&mut app);
    let fist = add_zone(&mut app, boxer.hand, FIST);
    let world = app.world_mut();
    let on_hand = (GlyphLight::default(), ChildOf(boxer.hand));
    let lamp = world.spawn(on_hand).id();
    let other = world.spawn(GlyphLight::default()).id();
    assert!(world.get_entity(fist).is_ok());
    world.despawn(boxer.entity);
    assert!(world.get_entity(fist).is_err());
    assert!(world.get_entity(lamp).is_err());
    assert!(world.get_entity(other).is_ok());
}

#[test]
fn a_missing_joint_is_named() {
    let mut app = world_with_floor();
    let boxer = boxer(&mut app);
    assert_eq!(joint(&mut app, boxer.entity, "hand"), Ok(boxer.hand));
    let name = "tail".to_owned();
    let error = joint(&mut app, boxer.entity, "tail");
    assert_eq!(error, Err(JointError::UnknownJoint { name }));
    app.world_mut().despawn(boxer.entity);
    let error = joint(&mut app, boxer.entity, "hand");
    assert_eq!(error, Err(JointError::UnknownThing));
}

#[test]
fn a_clip_played_once_stays_at_its_end() {
    let mut app = world_with_floor();
    let boxer = boxer(&mut app);
    let reach = |app: &mut App| place_in_world(app, boxer.hand).unwrap().x;
    boxer.punch(&mut app);
    wait(&mut app, 1.5);
    assert_eq!(reach(&mut app), 3.0);
    boxer.punch(&mut app);
    app.update();
    assert!(reach(&mut app) < 2.3);
}
