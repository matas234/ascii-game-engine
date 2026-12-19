//! Things in a level 16 km out, where places in the world are rounded to 1 or 2 mm.

use super::*;

const FAR: Vec3 = vec3(16_000.0, -16_000.0, 0.0);

fn place_in(app: &mut App, level: Entity, things: &[Entity]) {
    app.world_mut().entity_mut(level).add_children(things);
}

/// A level with a floor, and a wall that is turned a little.
fn far_level(app: &mut App) -> (Entity, Entity) {
    let floor = add(app, vec3(40.0, 40.0, 1.0), Vec3::NEG_Z, SOLID);
    let wall = add(app, vec3(1.0, 4.0, 2.0), vec3(5.1234, 0.3, 0.0), SOLID);
    let mut place = app.world_mut().get_mut::<Transform>(wall).unwrap();
    place.rotate_z(0.1);
    let far = Transform::from_translation(FAR);
    let level = app.world_mut().spawn(far).id();
    place_in(app, level, &[floor, wall]);
    (level, wall)
}

#[test]
fn physics_leaves_the_places_of_solids_alone() {
    let mut app = empty_world();
    let (_, wall) = far_level(&mut app);
    let before = *get::<Transform>(&app, wall);
    wait(&mut app, 1.0);
    assert_eq!(*get::<Transform>(&app, wall), before);
}

#[test]
fn people_and_crates_at_rest_do_not_creep() {
    let mut app = empty_world();
    let (level, _) = far_level(&mut app);
    let person = person(&mut app, vec3(1.2345, 0.0, 0.0));
    let at = vec3(-2.3456, 0.0, 0.0);
    let crate_id = add(&mut app, Vec3::ONE, at, crate_of(20.0));
    place_in(&mut app, level, &[person, crate_id]);
    wait(&mut app, 3.0);
    let places = |app: &App| [person, crate_id].map(|thing| position(app, thing));
    let before = places(&app);
    wait(&mut app, 3.0);
    assert_eq!(places(&app), before);
}

#[test]
fn a_person_walks_there_as_fast_as_at_home() {
    let mut app = empty_world();
    let (level, _) = far_level(&mut app);
    let person = person(&mut app, Vec3::NEG_X * 5.0);
    place_in(&mut app, level, &[person]);
    walk(&mut app, person, Vec2::ZERO, 0.5);
    let before = position(&app, person);
    let (feet, footing) = walk(&mut app, person, vec2(2.0, 0.0), 3.0);
    assert!((feet.x - before.x - 6.0).abs() < 0.1, "{before} to {feet}");
    assert_eq!(footing, Footing::Ground);
}
