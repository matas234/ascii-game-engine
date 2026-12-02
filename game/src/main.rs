mod demo;
mod sphere_demo;
mod stress;

use std::path::Path;

use engine::Settings;

use crate::demo::Demo;
use crate::sphere_demo::SphereDemo;
use crate::stress::Stress;

const SNAPSHOT_SIZE: [u32; 2] = [1280, 720];
const BENCHMARK_FRAMES: u32 = 200;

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
    let sphere = arguments.iter().any(|argument| argument == "--sphere");
    if let Some(path) = option_value(&arguments, "--snapshot") {
        save_snapshot(sphere, Path::new(path));
        return;
    }
    if sphere {
        engine::run(Settings::default(), SphereDemo::new());
        return;
    }
    engine::run(Settings::default(), Demo::new());
}

fn save_snapshot(sphere: bool, path: &Path) {
    let saved = if sphere {
        engine::save_snapshot(&SphereDemo::new(), SNAPSHOT_SIZE, path)
    } else {
        engine::save_snapshot(&Demo::new(), SNAPSHOT_SIZE, path)
    };
    saved.expect("saved snapshot");
}
