//! Walks the hero through the real level. Needs a graphics card, and Blender unless
//! the level has been loaded before.

use std::error::Error;

use engine::offscreen::Offscreen;
use engine::prelude::*;

use crate::courtyard::Courtyard;

type TestResult = Result<(), Box<dyn Error>>;

const UPDATES_PER_SECOND: f32 = 60.0;

// The camera looks along the diagonal, so two keys walk along an axis.
const EAST: [KeyCode; 2] = [KeyCode::KeyW, KeyCode::KeyD];
const WEST: [KeyCode; 2] = [KeyCode::KeyS, KeyCode::KeyA];
const NORTH: [KeyCode; 2] = [KeyCode::KeyW, KeyCode::KeyA];

/// Every place the hero passes while keys are held.
fn walk(
    from: Vec2,
    keys: &[KeyCode],
    seconds: f32,
) -> Result<Vec<Vec3>, Box<dyn Error>> {
    let mut stage = Offscreen::new([64, 64], Courtyard::start)?;
    stage.update(&Input::default());
    stage.game.place_hero(&mut stage.world, from);
    let input = Input::holding(keys.iter().copied());
    let updates = (seconds * UPDATES_PER_SECOND) as u32;
    let places = (0..updates).map(|_| {
        stage.update(&input);
        stage.game.hero_position(&stage.world)
    });
    Ok(places.collect())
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
    let mut stage = Offscreen::new([64, 64], Courtyard::start)?;
    stage.update(&Input::default());
    stage.game.place_hero(&mut stage.world, vec2(9.5, 2.5));
    let input = Input::holding(NORTH);
    let mut visits = (0..180).map(|_| {
        stage.update(&input);
        stage.game.hero_is_in_the_chapel(&stage.world)
    });
    assert_eq!(visits.next(), Some(false));
    assert_eq!(visits.last(), Some(true));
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
    let mut stage = Offscreen::new([64, 64], Courtyard::start)?;
    let mut floating = (0..600).map(|_| {
        stage.update(&Input::default());
        stage.game.floating_props(&stage.world)
    });
    assert_eq!(floating.next(), Some(0));
    assert!(floating.skip(180).all(|count| count == 3));
    Ok(())
}

#[test]
fn a_swing_sends_a_crate_flying() -> TestResult {
    let mut stage = Offscreen::new([64, 64], Courtyard::start)?;
    let idle = Input::default();
    (0..120).for_each(|_| stage.update(&idle));
    // A crate lies a step to the south, where the hero looks at first.
    stage.game.place_hero(&mut stage.world, vec2(-9.4, -12.1));
    let before = stage.game.props().positions(&stage.world);
    let swing = Input::holding([KeyCode::KeyF]);
    (0..60).for_each(|_| stage.update(&swing));
    let after = stage.game.props().positions(&stage.world);
    let moved = before.iter().zip(&after).map(|(a, b)| a.distance(*b));
    let furthest = moved.fold(0.0, f32::max);
    assert!(furthest > 0.7, "{furthest}");
    Ok(())
}

#[test]
fn the_dragon_bites_who_comes_too_close() -> TestResult {
    let mut stage = Offscreen::new([64, 64], Courtyard::start)?;
    let idle = Input::default();
    stage.update(&idle);
    let from = vec2(-14.0, 9.4);
    stage.game.place_hero(&mut stage.world, from);
    (0..180).for_each(|_| stage.update(&idle));
    let end = stage.game.hero_position(&stage.world);
    assert!(end.truncate().distance(from) > 1.5, "{end}");
    Ok(())
}

#[test]
fn a_jump_ends_in_one_landing() -> TestResult {
    let mut stage = Offscreen::new([64, 64], Courtyard::start)?;
    let idle = Input::default();
    (0..60).for_each(|_| stage.update(&idle));
    stage.update(&Input::holding([KeyCode::Space]));
    let landings = (0..120).filter(|_| {
        stage.update(&idle);
        stage.game.hero_has_landed()
    });
    assert_eq!(landings.count(), 1);
    Ok(())
}
