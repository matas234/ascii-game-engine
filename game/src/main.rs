mod demo;
mod stress;

use std::path::Path;

use engine::Settings;

use crate::demo::Demo;
use crate::stress::Stress;

const SNAPSHOT_SIZE: [u32; 2] = [1280, 720];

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
    };
    engine::run(settings, Stress::new(glyph_count));
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if let Some(glyph_count) = option_value(&arguments, "--stress") {
        run_stress_test(glyph_count);
        return;
    }
    if let Some(path) = option_value(&arguments, "--snapshot") {
        engine::save_snapshot(&Demo::new(), SNAPSHOT_SIZE, Path::new(path))
            .expect("saved snapshot");
        return;
    }
    engine::run(Settings::default(), Demo::new());
}
