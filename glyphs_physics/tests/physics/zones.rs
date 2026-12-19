use bevy::gltf::GltfExtras;
use glyphs_physics::{Crossing, Inside, Region, Way, Zone, ZoneError};

use super::*;

/// Two metres wide, and three metres to the east.
fn zone_in_the_east(app: &mut App) -> Entity {
    let size = Vec3::splat(2.0);
    let place = Transform::from_translation(Vec3::X * 3.0);
    let zone = Zone::new(Region::Box { size });
    app.world_mut().spawn((zone, place)).id()
}

pub fn inside(app: &App, zone: Entity) -> Vec<Entity> {
    get::<Inside>(app, zone).iter().collect()
}

/// What crossed since the last call.
pub fn crossings(app: &mut App) -> Vec<Crossing> {
    let mut messages = app.world_mut().resource_mut::<Messages<Crossing>>();
    messages.drain().collect()
}

/// Every crossing while someone walks east for a while.
fn walk_east(app: &mut App, person: Entity, seconds: f32) -> Vec<Crossing> {
    steer(app, person, vec2(2.0, 0.0));
    let ticks = (seconds / SECONDS) as u32;
    let crossings = (0..ticks).flat_map(|_| {
        app.update();
        crossings(app)
    });
    crossings.collect()
}

#[test]
fn a_person_goes_in_and_out_of_a_zone_once() {
    let mut app = world_with_floor();
    let zone = zone_in_the_east(&mut app);
    let thing = person(&mut app, Vec3::ZERO);
    let crossing = |way| Crossing { zone, thing, way };
    assert_eq!(walk_east(&mut app, thing, 1.5), [crossing(Way::In)]);
    assert_eq!(inside(&app, zone), [thing]);
    assert_eq!(walk_east(&mut app, thing, 1.5), [crossing(Way::Out)]);
    assert_eq!(inside(&app, zone), []);
}

#[test]
fn a_zone_stops_neither_people_nor_rays() {
    let mut app = world_with_floor();
    zone_in_the_east(&mut app);
    let person = person(&mut app, Vec3::ZERO);
    walk_east(&mut app, person, 2.0);
    assert!(position(&app, person).x > 3.8);
    let (_, hit) = cast_down(&mut app, vec3(3.0, 2.0, 5.0)).unwrap();
    assert!(hit.z.abs() < 1e-3);
}

#[test]
fn a_zone_notices_a_crate_at_rest_but_not_the_floor() {
    let mut app = world_with_floor();
    let crate_id = add(&mut app, Vec3::ONE, Vec3::X * 3.0, crate_of(20.0));
    wait(&mut app, 3.0);
    let zone = zone_in_the_east(&mut app);
    wait(&mut app, 0.1);
    assert_eq!(inside(&app, zone), [crate_id]);
}

#[test]
fn what_despawns_goes_out() {
    let mut app = world_with_floor();
    let zone = zone_in_the_east(&mut app);
    let thing = person(&mut app, Vec3::X * 3.0);
    wait(&mut app, 0.1);
    assert_eq!(inside(&app, zone), [thing]);
    crossings(&mut app);
    app.world_mut().despawn(thing);
    app.update();
    let way = Way::Out;
    assert_eq!(crossings(&mut app), [Crossing { zone, thing, way }]);
}

#[test]
fn a_removed_zone_reports_nothing() {
    let mut app = world_with_floor();
    let zone = zone_in_the_east(&mut app);
    person(&mut app, Vec3::X * 3.0);
    wait(&mut app, 0.1);
    crossings(&mut app);
    app.world_mut().despawn(zone);
    app.update();
    assert_eq!(crossings(&mut app), []);
}

#[test]
fn properties_from_blender_say_how_big_a_zone_is() {
    let region = |properties: &str| {
        let value = properties.to_owned();
        Zone::from_extras(&GltfExtras { value }).map(|zone| zone.region)
    };
    let size = vec3(1.0, 2.0, 3.0);
    let sized = region(r#"{"size": [1, 2, 3]}"#).unwrap();
    assert_eq!(sized, Region::Box { size });
    let round = region(r#"{"radius": 4}"#).unwrap();
    assert_eq!(round, Region::Ball { radius: 4.0 });
    assert!(matches!(region("{}"), Err(ZoneError::NoRegion)));
    let wrong = region(r#"{"size": "big"}"#);
    assert!(matches!(wrong, Err(ZoneError::Unreadable(_))));
}
