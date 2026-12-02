use eframe::egui::{Key, Modifiers, Pos2, Vec2 as ScreenVec};
use egui_kittest::Harness;
use engine::glam::Vec4;

use super::*;
use crate::brush::BrushMode;

const WINDOW: ScreenVec = ScreenVec::new(1000.0, 700.0);

fn harness(path: Option<PathBuf>) -> Harness<'static, EditorApp> {
    Harness::builder()
        .with_size(WINDOW)
        .wgpu()
        .build_eframe(|context| EditorApp::new(context, path))
}

/// Presses at the first point, moves through the rest and releases.
fn drag(harness: &mut Harness<EditorApp>, points: &[Pos2]) {
    harness.drag_at(points[0]);
    harness.step();
    for &point in &points[1..] {
        harness.hover_at(point);
        harness.step();
    }
    harness.drop_at(points[points.len() - 1]);
    harness.run();
}

/// Saves what the harness draws to `EDITOR_SNAPSHOT`, if set, to look at.
fn save_snapshot_if_asked(harness: &mut Harness<EditorApp>, name: &str) {
    let Some(directory) = std::env::var_os("EDITOR_SNAPSHOT") else {
        return;
    };
    let image = harness.render().expect("the harness renders with wgpu");
    image.save(Path::new(&directory).join(name)).unwrap();
}

#[test]
fn a_draw_stroke_adds_glyphs_and_undo_removes_them() {
    let mut harness = harness(None);
    harness.state_mut().tool = Tool::Brush;
    let brush = &mut harness.state_mut().brush;
    brush.mode = BrushMode::Draw;
    brush.colour = Vec4::new(1.0, 0.3, 0.1, 1.0);
    let centre = Pos2::new(600.0, 350.0);
    let points: Vec<Pos2> = (0..8)
        .map(|step| centre + ScreenVec::new(step as f32 * 20.0, 0.0))
        .collect();
    drag(&mut harness, &points);
    let drawn = harness.state().document.frames()[0].glyphs.len();
    assert!(drawn > 8, "{drawn} glyphs");
    save_snapshot_if_asked(&mut harness, "editor-draw.png");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run();
    assert!(harness.state().document.frames()[0].glyphs.is_empty());
}

#[test]
fn clicking_a_glyph_selects_it_and_frames_follow_it() {
    let mut harness = harness(None);
    harness.state_mut().tool = Tool::Brush;
    harness.state_mut().brush.mode = BrushMode::Draw;
    drag(&mut harness, &[Pos2::new(600.0, 350.0)]);
    harness.key_press(Key::V);
    harness.run();
    drag(&mut harness, &[Pos2::new(600.0, 350.0)]);
    let state = harness.state();
    let selected = state.selected.expect("a glyph is selected");
    assert_eq!(state.current_frame().glyphs[0].id, selected);
    harness
        .state_mut()
        .apply_frame_action(FrameAction::Duplicate);
    harness.run();
    assert_eq!(harness.state().frame, 1);
    assert!(harness.state().selected_index().is_some());
    save_snapshot_if_asked(&mut harness, "editor-select.png");
}

const ROBOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../game/assets/robot.json");

#[test]
fn opened_art_is_framed_and_plays_its_frames() {
    let mut harness = harness(Some(PathBuf::from(ROBOT)));
    harness.run();
    assert_eq!(harness.state().document.frames().len(), 2);
    let canvas = harness.state().canvas.camera;
    assert!(canvas.pixels_per_unit > 1.0, "{canvas:?}");
    save_snapshot_if_asked(&mut harness, "editor-robot.png");
    harness.key_press(Key::Space);
    let frames_shown: Vec<usize> = (0..20)
        .map(|_| {
            harness.step();
            harness.state().frame
        })
        .collect();
    let first_change = frames_shown.iter().position(|&frame| frame == 1);
    let looped = first_change.is_some_and(|start| frames_shown[start..].contains(&0));
    assert!(looped, "{frames_shown:?}");
}
