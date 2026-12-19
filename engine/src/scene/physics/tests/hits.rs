use glam::Mat4;

use super::*;
use crate::asset::{Clip, ClipId, Joint, JointPose, Key, Rig, Track};
use crate::scene::{JointError, JointId, Light, Region, Way, Zone, ZoneId};

const FIST: Region = Region::Ball { radius: 0.2 };

fn joint(name: &str, parent: Option<usize>, offset: Vec3) -> Joint {
    Joint {
        name: name.to_owned(),
        parent,
        inverse_bind: Mat4::from_translation(-offset),
        rest: JointPose {
            translation: offset,
            ..JointPose::IDENTITY
        },
    }
}

/// An arm one metre up. Its hand reaches from one metre to three in one second.
fn arm() -> Rig {
    let key = |seconds, reach| Key {
        seconds,
        value: Vec3::X * reach,
    };
    let punch = Clip {
        name: "Punch".to_owned(),
        seconds: 1.0,
        tracks: vec![Track {
            joint: 1,
            translations: vec![key(0.0, 1.0), key(1.0, 3.0)],
            ..Track::default()
        }],
    };
    let joints = vec![
        joint("shoulder", None, Vec3::Z),
        joint("hand", Some(0), Vec3::X),
    ];
    Rig::new(joints, vec![punch]).unwrap()
}

struct Boxer {
    object: ObjectId,
    hand: JointId,
    punch: ClipId,
}

/// Someone at the origin with that arm.
fn boxer(world: &mut World) -> Boxer {
    let parts = block(vec3(0.6, 0.6, 1.8)).parts().to_vec();
    let model = Model::new(parts, Some(arm())).unwrap();
    let punch = model.rig().unwrap().clip("Punch").unwrap();
    let model = world.add_model(model).unwrap();
    let object = world.spawn(Object::actor(model));
    world.add_body(object, &PERSON).unwrap();
    let hand = world.joint(object, "hand").unwrap();
    Boxer {
        object,
        hand,
        punch,
    }
}

/// The share of a second until something goes into a zone, if it does within two.
fn seconds_until_hit(world: &mut World, zone: ZoneId) -> Option<(f32, ObjectId)> {
    (1..=120).find_map(|tick| {
        world.begin_tick(SECONDS);
        let mut crossings = world.crossings().iter();
        let hit = crossings.find(|hit| hit.zone == zone && hit.way == Way::In)?;
        Some((tick as f32 * SECONDS, hit.object))
    })
}

#[test]
fn a_punch_lands_when_the_hand_gets_there() {
    let mut world = world_with_floor();
    let boxer = boxer(&mut world);
    let at = Vec3::X * 2.7;
    let crate_id = add(&mut world, vec3(1.0, 1.0, 2.0), at, &crate_of(50.0));
    let fist = world.add_zone(Zone::on_joint(boxer.hand, FIST));
    assert_eq!(seconds_until_hit(&mut world, fist), None);
    world
        .object_mut(boxer.object)
        .unwrap()
        .play_once(boxer.punch);
    // The crate begins at 2.2 metres, and the fist is 0.2 wide.
    let (seconds, object) = seconds_until_hit(&mut world, fist).unwrap();
    assert!((seconds - 0.5).abs() < 0.04, "{seconds}");
    assert_eq!(object, crate_id);
}

#[test]
fn a_hit_shape_turns_with_its_object_and_can_be_shifted() {
    let mut world = world_with_floor();
    let boxer = boxer(&mut world);
    world.object_mut(boxer.object).unwrap().face(Vec3::X);
    let crate_id = add(&mut world, Vec3::ONE, vec3(1.0, 1.0, 0.0), &crate_of(50.0));
    let reach = Zone::on_joint(boxer.hand, FIST).shifted(Vec3::NEG_Y);
    let zone = world.add_zone(reach);
    world.begin_tick(SECONDS);
    assert!(world.objects_in(zone).eq([crate_id]));
}

#[test]
fn only_some_hit_shapes_notice_walls() {
    let mut world = world_with_floor();
    let boxer = boxer(&mut world);
    let wall = add(&mut world, vec3(0.3, 4.0, 4.0), Vec3::X, &SOLID);
    let soft = world.add_zone(Zone::on_joint(boxer.hand, FIST));
    let hard = world.add_zone(Zone::on_joint(boxer.hand, FIST).noticing_solids());
    world.begin_tick(SECONDS);
    assert_eq!(world.objects_in(soft).count(), 0);
    assert!(world.objects_in(hard).eq([wall]));
}

#[test]
fn nobody_hits_themselves_or_hits_once_gone() {
    let mut world = world_with_floor();
    let boxer = boxer(&mut world);
    let shoulder = world.joint(boxer.object, "shoulder").unwrap();
    let chest = world.add_zone(Zone::on_joint(shoulder, FIST).noticing_solids());
    world.begin_tick(SECONDS);
    assert_eq!(world.objects_in(chest).count(), 0);
    let other = person(&mut world, Vec3::ZERO);
    world.begin_tick(SECONDS);
    assert!(world.objects_in(chest).eq([other]));
    world.despawn(boxer.object);
    world.begin_tick(SECONDS);
    assert_eq!(world.objects_in(chest).count(), 0);
    assert_eq!(world.joint_transform(shoulder), None);
}

#[test]
fn zones_and_lights_on_a_joint_go_with_their_object() {
    let mut world = world_with_floor();
    let boxer = boxer(&mut world);
    world.add_zone(Zone::on_joint(boxer.hand, FIST));
    let lamp = world.add_light(Light::on_joint(boxer.hand));
    let other = world.add_light(Light::at(Vec3::Z));
    assert_eq!(world.physics.zone_count(), 1);
    world.despawn(boxer.object);
    assert_eq!(world.physics.zone_count(), 0);
    assert!(world.light_mut(lamp).is_none());
    assert!(world.light_mut(other).is_some());
}

#[test]
fn a_missing_joint_is_named() {
    let mut world = world_with_floor();
    let boxer = boxer(&mut world);
    let name = "tail".to_owned();
    let error = world.joint(boxer.object, "tail");
    assert_eq!(error, Err(JointError::UnknownJoint { name }));
    world.despawn(boxer.object);
    let error = world.joint(boxer.object, "hand");
    assert_eq!(error, Err(JointError::UnknownObject));
}

#[test]
fn a_clip_played_once_stays_at_its_end() {
    let mut world = world_with_floor();
    let boxer = boxer(&mut world);
    let reach = |world: &World| world.joint_transform(boxer.hand).unwrap().position.x;
    world
        .object_mut(boxer.object)
        .unwrap()
        .play_once(boxer.punch);
    wait(&mut world, 1.5);
    assert_eq!(reach(&world), 3.0);
    let object = world.object_mut(boxer.object).unwrap();
    assert!((object.seconds_into(boxer.punch).unwrap() - 1.5).abs() < 0.05);
    object.play(boxer.punch);
    world.begin_tick(SECONDS);
    assert!(reach(&world) < 2.3);
}
