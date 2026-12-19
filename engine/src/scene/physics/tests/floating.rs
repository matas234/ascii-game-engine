use super::*;
use crate::scene::{Area, Water};

const LEVEL: f32 = 3.0;

/// Four metres of water above the floor, ten metres wide.
fn world_with_water(swell: f32) -> World {
    let mut world = world_with_floor();
    world.add_water(Water {
        area: Area::around(Vec2::ZERO, Vec2::splat(10.0)),
        level: LEVEL,
        swell,
    });
    world
}

/// How high the middle of a crate one metre wide is, however it has rolled.
fn middle(world: &World, id: ObjectId) -> f32 {
    let transform = world.object(id).unwrap().transform;
    (transform.position + transform.rotation * Vec3::Z * 0.5).z
}

/// The same, in each update.
fn middles(world: &mut World, id: ObjectId, seconds: f32) -> Vec<f32> {
    let ticks = (seconds / SECONDS) as u32;
    let middles = (0..ticks).map(|_| {
        world.begin_tick(SECONDS);
        middle(world, id)
    });
    middles.collect()
}

#[test]
fn a_raft_floats_as_deep_as_it_is_heavy() {
    let size = vec3(2.0, 2.0, 0.5);
    for (kilograms, draft) in [(200.0, 0.05), (800.0, 0.2), (1600.0, 0.4)] {
        let mut world = world_with_water(0.0);
        let at = Vec3::Z * (LEVEL + 0.1);
        let raft = add(&mut world, size, at, &crate_of(kilograms));
        wait(&mut world, 10.0);
        let bottom = position(&world, raft).z;
        assert!((bottom - LEVEL + draft).abs() < 0.02, "{bottom} {draft}");
        let submerged = world.submerged(raft).unwrap();
        assert!((submerged - draft / size.z).abs() < 0.04, "{submerged}");
    }
}

#[test]
fn what_is_denser_than_water_sinks() {
    let mut world = world_with_water(0.0);
    let at = Vec3::Z * LEVEL;
    let crate_id = add(&mut world, Vec3::ONE, at, &crate_of(2000.0));
    wait(&mut world, 6.0);
    assert!(position(&world, crate_id).z < 0.05);
    assert_eq!(world.submerged(crate_id), Some(1.0));
}

#[test]
fn beside_the_water_things_fall() {
    let mut world = world_with_water(0.0);
    let at = vec3(8.0, 0.0, LEVEL);
    let crate_id = add(&mut world, Vec3::ONE, at, &crate_of(100.0));
    wait(&mut world, 4.0);
    assert!(position(&world, crate_id).z < 0.05);
    assert_eq!(world.submerged(crate_id), Some(0.0));
}

#[test]
fn a_light_crate_splashes_down_without_flying_off() {
    let mut world = world_with_water(0.0);
    let dropped = LEVEL + 2.0;
    let crate_id = add(&mut world, Vec3::ONE, Vec3::Z * dropped, &crate_of(15.0));
    let all = middles(&mut world, crate_id, 10.0);
    let landed = all.iter().position(|&z| z < LEVEL + 0.5).unwrap();
    let bounce = all[landed..].iter().copied().fold(f32::MIN, f32::max);
    assert!(bounce < LEVEL + 1.3, "{bounce}");
    let rest = all.last().unwrap();
    assert!((rest - LEVEL - 0.485).abs() < 0.1, "{rest}");
}

#[test]
fn swell_keeps_a_crate_bobbing() {
    let mut world = world_with_water(0.1);
    let at = Vec3::Z * LEVEL;
    let crate_id = add(&mut world, Vec3::ONE, at, &crate_of(250.0));
    wait(&mut world, 10.0);
    let all = middles(&mut world, crate_id, 10.0);
    let (low, high) = all.iter().fold((f32::MAX, f32::MIN), |(low, high), &z| {
        (low.min(z), high.max(z))
    });
    assert!((0.05..0.3).contains(&(high - low)), "{low} to {high}");
}

#[test]
fn water_added_later_lifts_what_lies_there() {
    let mut world = world_with_floor();
    let crate_id = add(&mut world, Vec3::ONE, Vec3::ZERO, &crate_of(100.0));
    wait(&mut world, 5.0);
    let water = world.add_water(Water {
        area: Area::around(Vec2::ZERO, Vec2::splat(10.0)),
        level: LEVEL,
        swell: 0.0,
    });
    wait(&mut world, 5.0);
    let afloat = middle(&world, crate_id);
    assert!(afloat > LEVEL, "{afloat}");
    world.remove_water(water);
    wait(&mut world, 4.0);
    let fallen = middle(&world, crate_id);
    assert!((fallen - 0.5).abs() < 0.05, "{fallen}");
}

#[test]
fn a_crate_as_light_as_cork_comes_to_rest() {
    let mut world = world_with_water(0.0);
    let at = Vec3::Z * (LEVEL + 0.2);
    let crate_id = add(&mut world, Vec3::ONE, at, &crate_of(8.0));
    wait(&mut world, 15.0);
    let all = middles(&mut world, crate_id, 2.0);
    let moved = all.iter().map(|z| (z - all[0]).abs()).fold(0.0, f32::max);
    assert!(moved < 0.005, "{moved}");
}
