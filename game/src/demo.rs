use std::time::Duration;

use engine::glam::{Vec3, Vec4};
use engine::{Flipbook, Game, Glyph, GlyphArt, Scene};

const PIXELS_PER_UNIT: f32 = 64.0;
const ROBOT_ASSET: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/robot.json");
const ROBOT_POSITION: Vec3 = Vec3::new(5.5, -5.2, 0.0);
const ROBOT_SCALE: f32 = 0.8;
const TEXT_LEFT: f32 = -9.5;
const LINE_SPACING: f32 = 1.2;
const SAMPLE_LINES: [&str; 3] = [
    "The quick brown fox jumps over the lazy dog 0123456789 !?#@&%",
    "─│┌┐└┘├┤┬┴┼ ░▒▓█▀▄ ≈·•∙ ←↑→↓ ●◆▲ éñüß",
    r#"[o_o] /|\ <=> {*} ~~~ ### ::: ... ,,, ''' """"#,
];

/// The first milestone: text at several sizes, glow, and a looping flipbook.
pub struct Demo {
    robot: Flipbook,
}

impl Demo {
    pub fn new() -> Self {
        let art = GlyphArt::load(ROBOT_ASSET)
            .unwrap_or_else(|error| panic!("{ROBOT_ASSET}: {error}"));
        Self {
            robot: Flipbook::new(art),
        }
    }
}

impl Game for Demo {
    fn update(&mut self, delta: Duration) {
        self.robot.update(delta);
    }

    fn draw(&self, scene: &mut Scene) {
        scene.camera.pixels_per_unit = PIXELS_PER_UNIT;
        draw_samples(scene);
        draw_glow_sample(scene);
        self.robot.draw(scene, ROBOT_POSITION, ROBOT_SCALE);
    }
}

fn draw_samples(scene: &mut Scene) {
    let white = Vec4::ONE;
    scene.push_text("ASCII ≈░▒▓█", Vec3::new(TEXT_LEFT, 4.8, 0.0), 1.0, white);
    for (size_in_pixels, top) in [(24.0, 3.6), (12.0, 1.6)] {
        let scale = size_in_pixels / PIXELS_PER_UNIT;
        for (row, line) in SAMPLE_LINES.iter().enumerate() {
            let y = top - row as f32 * scale * LINE_SPACING;
            scene.push_text(line, Vec3::new(TEXT_LEFT, y, 0.0), scale, white);
        }
    }
}

fn draw_glow_sample(scene: &mut Scene) {
    let orange = Vec4::new(1.0, 0.45, 0.1, 1.0);
    for (column, character) in "@*≈".chars().enumerate() {
        let position = Vec3::new(-8.0 + column as f32 * 1.5, -3.0, 0.0);
        let mut glyph = Glyph::new(character, position, orange);
        glyph.glow = 2.0;
        glyph.rotation = column as f32 * 0.4;
        glyph.background = Vec4::new(0.05, 0.1, 0.4, 1.0);
        scene.push(glyph);
    }
}
