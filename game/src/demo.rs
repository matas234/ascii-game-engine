use std::time::Duration;

use engine::glam::{Vec2, Vec3, Vec4};
use engine::{Flipbook, Game, Glyph, GlyphArt, Input, KeyCode, MouseButton, Scene};

const PIXELS_PER_UNIT: f32 = 64.0;
const ROBOT_ASSET: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/robot.json");
const ROBOT_POSITION: Vec3 = Vec3::new(5.5, -5.2, 0.0);
const ROBOT_SCALE: f32 = 0.8;
const ROBOT_SPEED: f32 = 6.0;
const CURSOR_LAYER: f32 = 10.0;
const MOVE_KEYS: [(KeyCode, KeyCode, Vec2); 4] = [
    (KeyCode::ArrowLeft, KeyCode::KeyA, Vec2::NEG_X),
    (KeyCode::ArrowRight, KeyCode::KeyD, Vec2::X),
    (KeyCode::ArrowDown, KeyCode::KeyS, Vec2::NEG_Y),
    (KeyCode::ArrowUp, KeyCode::KeyW, Vec2::Y),
];
const TEXT_LEFT: f32 = -9.5;
const LINE_SPACING: f32 = 1.2;
const SAMPLE_LINES: [&str; 3] = [
    "The quick brown fox jumps over the lazy dog 0123456789 !?#@&%",
    "─│┌┐└┘├┤┬┴┼ ░▒▓█▀▄ ≈·•∙ ←↑→↓ ●◆▲ éñüß",
    r#"[o_o] /|\ <=> {*} ~~~ ### ::: ... ,,, ''' """"#,
];

/// The first milestone: text at several sizes, glow, and a looping flipbook. The
/// keys move the robot and a marker follows the mouse.
pub struct Demo {
    robot: Flipbook,
    robot_position: Vec3,
    cursor: Option<Vec2>,
    cursor_glows: bool,
}

impl Demo {
    pub fn new() -> Self {
        let art = GlyphArt::load(ROBOT_ASSET)
            .unwrap_or_else(|error| panic!("{ROBOT_ASSET}: {error}"));
        Self {
            robot: Flipbook::new(art),
            robot_position: ROBOT_POSITION,
            cursor: None,
            cursor_glows: false,
        }
    }
}

impl Game for Demo {
    fn update(&mut self, step: Duration, input: &Input) {
        self.robot.update(step);
        let movement = move_direction(input) * ROBOT_SPEED * step.as_secs_f32();
        self.robot_position += movement.extend(0.0);
        self.cursor = input.cursor_position();
        self.cursor_glows = input.mouse_held(MouseButton::Left);
    }

    fn draw(&self, scene: &mut Scene) {
        scene.camera.pixels_per_unit = PIXELS_PER_UNIT;
        draw_samples(scene);
        draw_glow_sample(scene);
        self.robot.draw(scene, self.robot_position, ROBOT_SCALE);
        self.draw_cursor(scene);
    }
}

impl Demo {
    fn draw_cursor(&self, scene: &mut Scene) {
        let Some(cursor) = self.cursor else {
            return;
        };
        let cyan = Vec4::new(0.3, 0.9, 1.0, 1.0);
        let mut glyph = Glyph::new('+', cursor.extend(CURSOR_LAYER), cyan);
        if self.cursor_glows {
            glyph.glow = 2.0;
        }
        scene.push(glyph);
    }
}

fn move_direction(input: &Input) -> Vec2 {
    MOVE_KEYS
        .iter()
        .filter(|(arrow, letter, _)| input.key_held(*arrow) || input.key_held(*letter))
        .map(|(_, _, direction)| *direction)
        .sum::<Vec2>()
        .normalize_or_zero()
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
