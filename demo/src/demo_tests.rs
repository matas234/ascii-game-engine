//! Walks the hero through the real level. Needs a graphics card, and Blender unless
//! the level has been loaded before.

use std::error::Error;
use std::thread::sleep;
use std::time::{Duration, Instant};

use bevy::prelude::*;
use glyphs::offscreen::Offscreen;
use glyphs_physics::{Buoyant, Inside};

use crate::hero::{Hero, Landed};
use crate::journey::{Chapel, Here, Place};
use crate::pond::is_afloat;
use crate::props::Prop;
use crate::studio::{HeldKeys, LONGEST_LOAD, place_hero, set_up};

type TestResult = Result<(), Box<dyn Error>>;

const UPDATES_PER_SECOND: f32 = 60.0;

// The camera looks along the diagonal, so two keys walk along an axis.
const EAST: [KeyCode; 2] = [KeyCode::KeyW, KeyCode::KeyD];
const WEST: [KeyCode; 2] = [KeyCode::KeyS, KeyCode::KeyA];
const NORTH: [KeyCode; 2] = [KeyCode::KeyW, KeyCode::KeyA];

/// The running demo.
struct Visit {
    stage: Offscreen,
}

#[derive(Default, Resource)]
struct Landings(u32);

impl Visit {
    /// One update is over, which makes the ground that the hero can be placed on.
    fn start() -> Result<Self, Box<dyn Error>> {
        let mut stage = set_up([64, 64], Place::Courtyard)?;
        stage.update()?;
        Ok(Self { stage })
    }

    fn start_at(at: Vec2) -> Result<Self, Box<dyn Error>> {
        let mut visit = Self::start()?;
        visit.place_hero(at)?;
        Ok(visit)
    }

    fn place_hero(&mut self, at: Vec2) -> TestResult {
        Ok(place_hero(&mut self.stage, at)?)
    }

    fn hold(&mut self, keys: &[KeyCode], updates: u32) -> TestResult {
        self.watch(keys, updates, |_| ()).map(|_| ())
    }

    /// What `look` sees after each update while keys are held.
    fn watch<T>(
        &mut self,
        keys: &[KeyCode],
        updates: u32,
        look: impl Fn(&mut World) -> T,
    ) -> Result<Vec<T>, Box<dyn Error>> {
        self.stage.app.insert_resource(HeldKeys(keys.to_vec()));
        let seen = (0..updates).map(|_| {
            self.stage.update()?;
            Ok(look(self.stage.app.world_mut()))
        });
        seen.collect()
    }

    fn see<T>(&mut self, look: impl Fn(&mut World) -> T) -> T {
        look(self.stage.app.world_mut())
    }

    /// Holds keys until the hero has gone through a door.
    fn go_to(&mut self, place: Place, keys: [KeyCode; 2]) -> TestResult {
        let start = Instant::now();
        while self.see(here) != Some(place) {
            self.hold(&keys, 1)?;
            if start.elapsed() > LONGEST_LOAD {
                return Err(format!("{place:?} is out of reach").into());
            }
            sleep(Duration::from_millis(1));
        }
        Ok(())
    }
}

fn here(world: &mut World) -> Option<Place> {
    let mut places = world.query::<&Here>();
    places.iter(world).next().map(|here| here.place)
}

fn hero_position(world: &mut World) -> Vec3 {
    let mut heroes = world.query_filtered::<&Transform, With<Hero>>();
    let hero = heroes.iter(world).next();
    hero.map_or(Vec3::NAN, |place| place.translation)
}

/// In the order of their names.
fn prop_positions(world: &mut World) -> Vec<Vec3> {
    let mut props = world.query_filtered::<(&Name, &Transform), With<Prop>>();
    let mut props: Vec<_> = props.iter(world).collect();
    props.sort_by_key(|(name, _)| *name);
    props.iter().map(|(_, place)| place.translation).collect()
}

fn floating_props(world: &mut World) -> usize {
    let mut props = world.query_filtered::<&Buoyant, With<Prop>>();
    props.iter(world).filter(|prop| is_afloat(prop)).count()
}

fn hero_is_in_the_chapel(world: &mut World) -> bool {
    let mut heroes = world.query_filtered::<Entity, With<Hero>>();
    let hero = heroes.iter(world).next();
    let mut chapels = world.query_filtered::<&Inside, With<Chapel>>();
    let mut chapels = chapels.iter(world);
    hero.is_some_and(|hero| chapels.any(|inside| inside.contains(hero)))
}

/// How far the one that moved the most has moved.
fn furthest(from: &[Vec3], to: &[Vec3]) -> f32 {
    let moved = from.iter().zip(to).map(|(a, b)| a.distance(*b));
    moved.fold(0.0, f32::max)
}

/// Every place the hero passes while keys are held.
fn walk(
    from: Vec2,
    keys: &[KeyCode],
    seconds: f32,
) -> Result<Vec<Vec3>, Box<dyn Error>> {
    let updates = (seconds * UPDATES_PER_SECOND) as u32;
    Visit::start_at(from)?.watch(keys, updates, hero_position)
}

fn end(places: &[Vec3]) -> Vec3 {
    places.last().copied().unwrap_or_default()
}

#[test]
fn the_hero_climbs_into_the_chapel() -> TestResult {
    let end = end(&walk(vec2(9.5, 2.5), &NORTH, 3.0)?);
    assert!((end.z - 0.3).abs() < 0.03 && end.y > 5.0, "{end}");
    Ok(())
}

#[test]
fn the_chapel_notices_the_hero() -> TestResult {
    let mut visit = Visit::start_at(vec2(9.5, 2.5))?;
    let visits = visit.watch(&NORTH, 180, hero_is_in_the_chapel)?;
    assert_eq!(visits.first(), Some(&false));
    assert_eq!(visits.last(), Some(&true));
    Ok(())
}

#[test]
fn a_chapel_wall_stops_the_hero() -> TestResult {
    let end = end(&walk(vec2(17.0, 7.0), &EAST, 4.0)?);
    assert!((17.0..20.0).contains(&end.x), "{end}");
    Ok(())
}

#[test]
fn the_dragon_is_in_the_way() -> TestResult {
    let places = walk(vec2(-14.0, 8.0), &NORTH, 5.0)?;
    let furthest = places.iter().map(|place| place.y).fold(8.0, f32::max);
    assert!(furthest < 13.0, "{furthest}");
    Ok(())
}

#[test]
fn the_hero_wades_through_the_pond() -> TestResult {
    let places = walk(vec2(-8.0, 1.0), &EAST, 6.0)?;
    let deepest = places.iter().map(|place| place.z).fold(0.0, f32::min);
    assert!(deepest < -0.4, "{deepest}");
    assert!(end(&places).x > 1.0, "{}", end(&places));
    Ok(())
}

#[test]
fn falling_off_the_world_leads_back_to_the_start() -> TestResult {
    let keys = [WEST[0], WEST[1], KeyCode::ShiftLeft];
    let places = walk(vec2(-18.0, -8.0), &keys, 3.0)?;
    let lowest = places.iter().map(|place| place.z).fold(0.0, f32::min);
    assert!(lowest < -5.0, "{lowest}");
    assert!(end(&places).z > -1.0, "{}", end(&places));
    Ok(())
}

#[test]
fn the_hero_jumps_on_the_spot_and_on_a_run() -> TestResult {
    let top = |keys: &[KeyCode]| {
        let places = walk(vec2(-10.0, -8.0), keys, 2.0)?;
        let from = places.first().map_or(0.0, |place| place.z);
        let top = places.iter().map(|place| place.z).fold(from, f32::max);
        Ok::<f32, Box<dyn Error>>(top - from)
    };
    let standing = top(&[KeyCode::Space])?;
    assert!((0.8..1.1).contains(&standing), "{standing}");
    let [first, second] = EAST;
    let running = top(&[first, second, KeyCode::ShiftLeft, KeyCode::Space])?;
    assert!((0.8..1.6).contains(&running), "{running}");
    Ok(())
}

#[test]
fn crates_and_a_barrel_float_in_the_pond() -> TestResult {
    let mut visit = Visit::start()?;
    assert_eq!(visit.see(floating_props), 0);
    let floating = visit.watch(&[], 599, floating_props)?;
    assert!(floating.iter().skip(180).all(|&count| count == 3));
    Ok(())
}

#[test]
fn a_swing_sends_a_crate_flying() -> TestResult {
    let mut visit = Visit::start()?;
    visit.hold(&[], 120)?;
    // A crate lies a step to the south, where the hero looks at first.
    visit.place_hero(vec2(-9.4, -12.1))?;
    let before = visit.see(prop_positions);
    visit.hold(&[KeyCode::KeyF], 60)?;
    let moved = furthest(&before, &visit.see(prop_positions));
    assert!(moved > 0.7, "{moved}");
    Ok(())
}

#[test]
fn the_dragon_bites_who_comes_too_close() -> TestResult {
    let from = vec2(-14.0, 9.4);
    let mut visit = Visit::start_at(from)?;
    visit.hold(&[], 180)?;
    let end = visit.see(hero_position);
    assert!(end.truncate().distance(from) > 1.5, "{end}");
    Ok(())
}

#[test]
fn a_jump_ends_in_one_landing() -> TestResult {
    let mut visit = Visit::start()?;
    visit.hold(&[], 60)?;
    let count = |_: On<Landed>, mut landings: ResMut<Landings>| landings.0 += 1;
    visit
        .stage
        .app
        .init_resource::<Landings>()
        .add_observer(count);
    visit.hold(&[KeyCode::Space], 1)?;
    visit.hold(&[], 120)?;
    assert_eq!(visit.see(|world| world.resource::<Landings>().0), 1);
    Ok(())
}

#[test]
fn the_dungeon_remembers_how_the_hero_left_it() -> TestResult {
    let mut visit = Visit::start_at(vec2(0.5, -8.5))?;
    visit.go_to(Place::Dungeon, NORTH)?;
    let arrived = visit.see(hero_position);
    assert!(arrived.distance(vec3(-4.0, 4.0, 0.0)) < 0.1, "{arrived}");
    // The same keys would lead straight back.
    visit.hold(&NORTH, 60)?;
    let waiting = visit.see(hero_position);
    assert!(waiting.distance(arrived) < 0.01, "{waiting}");
    visit.hold(&[], 1)?;

    let made = visit.see(prop_positions);
    assert_eq!(made.len(), 8);
    // Two barrels stand in the way to the west.
    visit.place_hero(vec2(-4.5, 0.0))?;
    visit.hold(&WEST, 90)?;
    visit.place_hero(vec2(-4.0, 3.0))?;
    visit.hold(&[], 180)?;
    let left = visit.see(prop_positions);
    assert!(furthest(&made, &left) > 0.2, "{left:?}");

    visit.go_to(Place::Courtyard, NORTH)?;
    let outside = visit.see(hero_position);
    assert!(outside.distance(vec3(0.5, -7.8, 0.0)) < 0.1, "{outside}");
    visit.hold(&[], 1)?;
    visit.place_hero(vec2(0.5, -8.5))?;
    visit.go_to(Place::Dungeon, NORTH)?;
    let found = visit.see(prop_positions);
    assert!(furthest(&left, &found) < 0.02, "{left:?} {found:?}");
    Ok(())
}
