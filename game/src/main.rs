mod demo;
mod dressing;
mod egg;
mod fox_demo;
mod ground;
mod level_demo;
mod materials_demo;
mod pond;
mod sphere_demo;
mod stress;
mod walk_demo;

use std::path::Path;

use engine::{Game, Settings};

use crate::demo::Demo;
use crate::fox_demo::FoxDemo;
use crate::level_demo::LevelDemo;
use crate::materials_demo::MaterialsDemo;
use crate::sphere_demo::SphereDemo;
use crate::stress::Stress;
use crate::walk_demo::WalkDemo;

const SNAPSHOT_SIZE: [u32; 2] = [1280, 720];
const BENCHMARK_FRAMES: u32 = 200;
// Radians: a three-quarter view, so the legs and tail overlap the body.
const FOX_START_TURN: f32 = 1.1;
// Seconds: by then the walking fox is mid-stride, on the side of its path
// nearest the camera.
const WALK_SNAPSHOT_TIME: f32 = 6.6;

fn option_value<'a>(arguments: &'a [String], name: &str) -> Option<&'a str> {
    let position = arguments.iter().position(|argument| argument == name)?;
    arguments.get(position + 1).map(String::as_str)
}

fn run_stress_test(glyph_count: &str) {
    let glyph_count = glyph_count.parse().expect("--stress takes a glyph count");
    let settings = Settings {
        title: format!("Stress test: {glyph_count} glyphs"),
        vsync: false,
        report_frame_time: true,
        ..Settings::default()
    };
    engine::run(settings, Stress::new(glyph_count));
}

fn run_benchmark(glyph_count: &str) {
    let glyph_count = glyph_count
        .parse()
        .expect("--benchmark takes a glyph count");
    let mut stress = Stress::new(glyph_count);
    let frame_time =
        engine::measure_frame_time(&mut stress, SNAPSHOT_SIZE, BENCHMARK_FRAMES);
    let [width, height] = SNAPSHOT_SIZE;
    let milliseconds = frame_time.as_secs_f64() * 1000.0;
    println!(
        "{glyph_count} glyphs at {width}x{height}: {milliseconds:.2} ms per frame"
    );
}

/// Times the chosen game's frames offscreen: update, draw and render.
fn report_frame_time(game: &mut dyn Game) {
    let frame_time = engine::measure_frame_time(game, SNAPSHOT_SIZE, BENCHMARK_FRAMES);
    let milliseconds = frame_time.as_secs_f64() * 1000.0;
    println!("{milliseconds:.2} ms per frame");
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if let Some(glyph_count) = option_value(&arguments, "--benchmark") {
        run_benchmark(glyph_count);
        return;
    }
    if let Some(glyph_count) = option_value(&arguments, "--stress") {
        run_stress_test(glyph_count);
        return;
    }
    let mut game = chosen_game(&arguments);
    if arguments.iter().any(|argument| argument == "--frame-time") {
        report_frame_time(game.as_mut());
        return;
    }
    if let Some(path) = option_value(&arguments, "--snapshot") {
        engine::save_snapshot(game.as_ref(), SNAPSHOT_SIZE, Path::new(path))
            .expect("saved snapshot");
        return;
    }
    engine::run(Settings::default(), game);
}

fn chosen_game(arguments: &[String]) -> Box<dyn Game> {
    let given = |flag: &str| arguments.iter().any(|argument| argument == flag);
    if given("--meadow") {
        return Box::new(LevelDemo::new().after(WALK_SNAPSHOT_TIME));
    }
    if given("--showcase") {
        return Box::new(WalkDemo::showcase().after(WALK_SNAPSHOT_TIME));
    }
    if given("--water") {
        return Box::new(WalkDemo::new().with_pond().after(WALK_SNAPSHOT_TIME));
    }
    if given("--cloth") {
        return Box::new(WalkDemo::new().dressed().after(WALK_SNAPSHOT_TIME));
    }
    if given("--walk") {
        return Box::new(WalkDemo::new().after(WALK_SNAPSHOT_TIME));
    }
    if given("--materials") {
        return Box::new(MaterialsDemo::new());
    }
    if given("--fox") {
        return Box::new(FoxDemo::new().turned(FOX_START_TURN));
    }
    if given("--sphere") {
        return Box::new(SphereDemo::new());
    }
    Box::new(Demo::new())
}
