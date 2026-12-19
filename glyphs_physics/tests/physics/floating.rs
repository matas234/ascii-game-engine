use glyphs_physics::{Buoyant, Water};

use super::*;

const LEVEL: f32 = 3.0;

/// Three metres of water above the floor, ten metres wide.
fn add_water(app: &mut App, swell: f32) -> Entity {
    let size = Vec2::splat(10.0);
    let surface = Transform::from_xyz(0.0, 0.0, LEVEL);
    app.world_mut().spawn((Water { size, swell }, surface)).id()
}

fn world_with_water(swell: f32) -> App {
    let mut app = world_with_floor();
    add_water(&mut app, swell);
    app
}

fn submerged(app: &App, entity: Entity) -> f32 {
    get::<Buoyant>(app, entity).submerged()
}

/// How high the middle of a crate one metre wide is, however it has rolled.
fn middle(app: &App, entity: Entity) -> f32 {
    let transform = get::<Transform>(app, entity);
    (transform.translation + transform.rotation * Vec3::Z * 0.5).z
}

/// The same, in each update.
fn middles(app: &mut App, entity: Entity, seconds: f32) -> Vec<f32> {
    let ticks = (seconds / SECONDS) as u32;
    let middles = (0..ticks).map(|_| {
        app.update();
        middle(app, entity)
    });
    middles.collect()
}

#[test]
fn a_raft_floats_as_deep_as_it_is_heavy() {
    let size = vec3(2.0, 2.0, 0.5);
    for (kilograms, draft) in [(200.0, 0.05), (800.0, 0.2), (1600.0, 0.4)] {
        let mut app = world_with_water(0.0);
        let at = Vec3::Z * (LEVEL + 0.1);
        let raft = add(&mut app, size, at, crate_of(kilograms));
        wait(&mut app, 10.0);
        let bottom = position(&app, raft).z;
        assert!((bottom - LEVEL + draft).abs() < 0.02, "{bottom} {draft}");
        let submerged = submerged(&app, raft);
        assert!((submerged - draft / size.z).abs() < 0.04, "{submerged}");
    }
}

#[test]
fn what_is_denser_than_water_sinks() {
    let mut app = world_with_water(0.0);
    let crate_id = add(&mut app, Vec3::ONE, Vec3::Z * LEVEL, crate_of(2000.0));
    wait(&mut app, 6.0);
    assert!(position(&app, crate_id).z < 0.05);
    assert_eq!(submerged(&app, crate_id), 1.0);
}

#[test]
fn beside_the_water_things_fall() {
    let mut app = world_with_water(0.0);
    let at = vec3(8.0, 0.0, LEVEL);
    let crate_id = add(&mut app, Vec3::ONE, at, crate_of(100.0));
    wait(&mut app, 4.0);
    assert!(position(&app, crate_id).z < 0.05);
    assert_eq!(submerged(&app, crate_id), 0.0);
}

#[test]
fn a_light_crate_splashes_down_without_flying_off() {
    let mut app = world_with_water(0.0);
    let dropped = LEVEL + 2.0;
    let crate_id = add(&mut app, Vec3::ONE, Vec3::Z * dropped, crate_of(15.0));
    let all = middles(&mut app, crate_id, 10.0);
    let landed = all.iter().position(|&z| z < LEVEL + 0.5).unwrap();
    let bounce = all[landed..].iter().copied().fold(f32::MIN, f32::max);
    assert!(bounce < LEVEL + 1.3, "{bounce}");
    let rest = all.last().unwrap();
    assert!((rest - LEVEL - 0.485).abs() < 0.1, "{rest}");
}

#[test]
fn swell_keeps_a_crate_bobbing() {
    let mut app = world_with_water(0.1);
    let crate_id = add(&mut app, Vec3::ONE, Vec3::Z * LEVEL, crate_of(250.0));
    wait(&mut app, 10.0);
    let all = middles(&mut app, crate_id, 10.0);
    let (low, high) = all.iter().fold((f32::MAX, f32::MIN), |(low, high), &z| {
        (low.min(z), high.max(z))
    });
    assert!((0.05..0.3).contains(&(high - low)), "{low} to {high}");
}

#[test]
fn water_added_later_lifts_what_lies_there() {
    let mut app = world_with_floor();
    let crate_id = add(&mut app, Vec3::ONE, Vec3::ZERO, crate_of(100.0));
    wait(&mut app, 5.0);
    let water = add_water(&mut app, 0.0);
    wait(&mut app, 5.0);
    let afloat = middle(&app, crate_id);
    assert!(afloat > LEVEL, "{afloat}");
    app.world_mut().despawn(water);
    wait(&mut app, 4.0);
    let fallen = middle(&app, crate_id);
    assert!((fallen - 0.5).abs() < 0.05, "{fallen}");
}

#[test]
fn a_crate_as_light_as_cork_comes_to_rest() {
    let mut app = world_with_water(0.0);
    let at = Vec3::Z * (LEVEL + 0.2);
    let crate_id = add(&mut app, Vec3::ONE, at, crate_of(8.0));
    wait(&mut app, 15.0);
    let all = middles(&mut app, crate_id, 2.0);
    let moved = all.iter().map(|z| (z - all[0]).abs()).fold(0.0, f32::max);
    assert!(moved < 0.005, "{moved}");
}
