use super::*;
use crate::asset::{Marker, Properties, PropertyError};
use crate::scene::{Crossing, Region, Transform, Way, Zone, ZoneId};

/// Two metres wide, and three metres to the east.
fn zone_in_the_east(world: &mut World) -> ZoneId {
    let size = Vec3::splat(2.0);
    world.add_zone(Zone::at(place(Vec3::X * 3.0), Region::Box { size }))
}

fn place(position: Vec3) -> Transform {
    Transform {
        position,
        ..Transform::default()
    }
}

/// Every crossing while someone walks east for a while.
fn walk_east(world: &mut World, id: ObjectId, seconds: f32) -> Vec<Crossing> {
    let ticks = (seconds / SECONDS) as u32;
    let crossings = (0..ticks).flat_map(|_| {
        world.begin_tick(SECONDS);
        world.walk(id, vec2(2.0, 0.0));
        world.crossings().to_vec()
    });
    crossings.collect()
}

#[test]
fn a_person_goes_in_and_out_of_a_zone_once() {
    let mut world = world_with_floor();
    let zone = zone_in_the_east(&mut world);
    let object = person(&mut world, Vec3::ZERO);
    let crossing = |way| Crossing { zone, object, way };
    assert_eq!(walk_east(&mut world, object, 1.5), [crossing(Way::In)]);
    assert!(world.objects_in(zone).eq([object]));
    assert_eq!(walk_east(&mut world, object, 1.5), [crossing(Way::Out)]);
    assert_eq!(world.objects_in(zone).count(), 0);
}

#[test]
fn a_zone_stops_neither_people_nor_rays() {
    let mut world = world_with_floor();
    zone_in_the_east(&mut world);
    let id = person(&mut world, Vec3::ZERO);
    walk_east(&mut world, id, 2.0);
    assert!(position(&world, id).x > 3.8);
    let hit = world.cast_ray(vec3(3.0, 2.0, 5.0), Vec3::NEG_Z, 10.0);
    assert!(hit.unwrap().position.z.abs() < 1e-3);
}

#[test]
fn a_zone_notices_a_crate_at_rest_but_not_the_floor() {
    let mut world = world_with_floor();
    let east = Vec3::X * 3.0;
    let crate_id = add(&mut world, Vec3::ONE, east, &crate_of(20.0));
    wait(&mut world, 3.0);
    let zone = zone_in_the_east(&mut world);
    wait(&mut world, 0.1);
    assert!(world.objects_in(zone).eq([crate_id]));
}

#[test]
fn what_despawns_goes_out() {
    let mut world = world_with_floor();
    let zone = zone_in_the_east(&mut world);
    let object = person(&mut world, Vec3::X * 3.0);
    wait(&mut world, 0.1);
    assert!(world.objects_in(zone).eq([object]));
    world.despawn(object);
    world.begin_tick(SECONDS);
    let way = Way::Out;
    assert_eq!(world.crossings(), [Crossing { zone, object, way }]);
}

#[test]
fn a_removed_zone_reports_nothing() {
    let mut world = world_with_floor();
    let zone = zone_in_the_east(&mut world);
    person(&mut world, Vec3::X * 3.0);
    wait(&mut world, 0.1);
    world.remove_zone(zone);
    world.begin_tick(SECONDS);
    assert!(world.crossings().is_empty());
    assert_eq!(world.objects_in(zone).count(), 0);
}

fn marker(properties: &str) -> Marker {
    let extras = serde_json::value::RawValue::from_string(properties.to_owned());
    Marker {
        name: "Chapel".to_owned(),
        transform: place(Vec3::X),
        properties: Properties::from_extras(&extras.ok()),
    }
}

#[test]
fn a_marker_says_how_big_its_zone_is() {
    let zone = |properties| Zone::from_marker(&marker(properties));
    let size = vec3(1.0, 2.0, 3.0);
    let here = place(Vec3::X);
    assert_eq!(
        zone(r#"{"size": [1, 2, 3]}"#),
        Ok(Zone::at(here, Region::Box { size }))
    );
    let radius = 4.0;
    assert_eq!(
        zone(r#"{"radius": 4}"#),
        Ok(Zone::at(here, Region::Ball { radius }))
    );
    let name = "size".to_owned();
    assert_eq!(zone("{}"), Err(PropertyError::Missing { name }));
}
