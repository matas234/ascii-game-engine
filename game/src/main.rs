use std::path::Path;
use std::time::Duration;

use engine::glam::{Vec3, Vec4};
use engine::{Game, Glyph, Scene, Settings};

const PIXELS_PER_UNIT: f32 = 64.0;
const SNAPSHOT_SIZE: [u32; 2] = [1280, 720];
const SAMPLE_LINES: [&str; 3] = [
    "The quick brown fox jumps over the lazy dog 0123456789 !?#@&%",
    "─│┌┐└┘├┤┬┴┼ ░▒▓█▀▄ ≈·•∙ ←↑→↓ ●◆▲ éñüß",
    r#"[o_o] /|\ <=> {*} ~~~ ### ::: ... ,,, ''' """"#,
];

struct Demo;

impl Game for Demo {
    fn update(&mut self, _delta: Duration) {}

    fn draw(&self, scene: &mut Scene) {
        scene.camera.pixels_per_unit = PIXELS_PER_UNIT;
        draw_samples(scene);
        draw_glow_sample(scene);
    }
}

fn draw_samples(scene: &mut Scene) {
    let white = Vec4::ONE;
    scene.push_text("ASCII ≈░▒▓█", Vec3::new(-9.5, 4.8, 0.0), 1.0, white);
    for (size_in_pixels, top) in [(24.0, 3.6), (12.0, 1.6)] {
        let scale = size_in_pixels / PIXELS_PER_UNIT;
        for (row, line) in SAMPLE_LINES.iter().enumerate() {
            let position = Vec3::new(-9.5, top - row as f32 * scale * 1.2, 0.0);
            scene.push_text(line, position, scale, white);
        }
    }
}

fn draw_glow_sample(scene: &mut Scene) {
    let orange = Vec4::new(1.0, 0.45, 0.1, 1.0);
    for (column, character) in "@*≈".chars().enumerate() {
        let mut glyph =
            Glyph::new(character, Vec3::new(column as f32 * 1.5, -2.5, 0.0), orange);
        glyph.glow = 2.0;
        glyph.rotation = column as f32 * 0.4;
        glyph.background = Vec4::new(0.05, 0.1, 0.4, 1.0);
        scene.push(glyph);
    }
}

fn option_value<'a>(arguments: &'a [String], name: &str) -> Option<&'a str> {
    let position = arguments.iter().position(|argument| argument == name)?;
    arguments.get(position + 1).map(String::as_str)
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if let Some(path) = option_value(&arguments, "--snapshot") {
        engine::save_snapshot(&Demo, SNAPSHOT_SIZE, Path::new(path))
            .expect("saved snapshot");
        return;
    }
    engine::run(Settings::default(), Demo);
}
