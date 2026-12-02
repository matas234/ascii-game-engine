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
    let selection = harness.state().selection.clone();
    assert_eq!(selection.len(), 1);
    harness
        .state_mut()
        .apply_frame_action(FrameAction::Duplicate);
    harness.run();
    let state = harness.state();
    assert_eq!(state.frame, 1);
    let ids_in_copy: Selection =
        state.current_frame().glyphs.iter().map(|g| g.id).collect();
    assert!(selection.is_subset(&ids_in_copy));
    save_snapshot_if_asked(&mut harness, "editor-select.png");
}

/// Draws one glyph per point with a one-cell brush, then switches to Select.
fn draw_cells(harness: &mut Harness<EditorApp>, points: &[Pos2]) {
    harness.state_mut().tool = Tool::Brush;
    let brush = &mut harness.state_mut().brush;
    brush.mode = BrushMode::Draw;
    brush.radius = 0.0;
    for &point in points {
        drag(harness, &[point]);
    }
    harness.state_mut().tool = Tool::Select;
    harness.run();
}

fn positions(harness: &Harness<EditorApp>) -> Vec<Vec2> {
    let glyphs = &harness.state().current_frame().glyphs;
    glyphs.iter().map(|g| g.glyph.position.truncate()).collect()
}

const ROW: [Pos2; 3] = [
    Pos2::new(600.0, 350.0),
    Pos2::new(630.0, 350.0),
    Pos2::new(660.0, 350.0),
];

#[test]
fn a_box_selects_glyphs_and_dragging_moves_them_by_whole_cells() {
    let mut harness = harness(None);
    draw_cells(&mut harness, &ROW);
    drag(
        &mut harness,
        &[Pos2::new(580.0, 320.0), Pos2::new(690.0, 380.0)],
    );
    assert_eq!(harness.state().selection.len(), 3);
    let before = positions(&harness);
    let start = ROW[0];
    drag(&mut harness, &[start, start + ScreenVec::new(20.0, 3.0)]);
    let cell_width = harness.state().canvas.character_width();
    let after = positions(&harness);
    for (old, new) in before.iter().zip(&after) {
        let moved = *new - *old;
        let one_cell = Vec2::new(cell_width, 0.0);
        assert!(moved.abs_diff_eq(one_cell, 1e-5), "{moved}");
    }
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run();
    assert_eq!(positions(&harness), before, "one drag is one undo step");
}

fn copied_text(harness: &Harness<EditorApp>) -> Option<String> {
    let commands = &harness.output().platform_output.commands;
    commands.iter().find_map(|command| match command {
        egui::OutputCommand::CopyText(text) => Some(text.clone()),
        _ => None,
    })
}

#[test]
fn copied_glyphs_paste_as_new_glyphs_under_the_pointer() {
    let mut harness = harness(None);
    draw_cells(&mut harness, &ROW[..2]);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run();
    harness.event(egui::Event::Copy);
    harness.step();
    let copied = copied_text(&harness).expect("copying fills the clipboard");
    harness.hover_at(Pos2::new(600.0, 450.0));
    harness.step();
    harness.event(egui::Event::Paste(copied));
    harness.run();
    let state = harness.state();
    assert_eq!(state.current_frame().glyphs.len(), 4);
    assert_eq!(state.selection.len(), 2);
    let new_ids = state.selection.iter().all(|&id| id > 2);
    assert!(new_ids, "pasted glyphs get new ids");
}

#[test]
fn typed_text_lands_on_the_grid_and_backspace_removes_it() {
    let mut harness = harness(None);
    harness.state_mut().tool = Tool::Text;
    drag(&mut harness, &[Pos2::new(600.0, 350.0)]);
    harness.event(egui::Event::Text("hi".to_owned()));
    harness.run();
    let glyphs = &harness.state().current_frame().glyphs;
    let typed: String = glyphs.iter().map(|g| g.glyph.character).collect();
    assert_eq!(typed, "hi");
    let placed = positions(&harness);
    let cell_width = harness.state().canvas.character_width();
    let step = placed[1] - placed[0];
    assert!(step.abs_diff_eq(Vec2::new(cell_width, 0.0), 1e-5), "{step}");
    harness.key_press(Key::V);
    harness.key_press(Key::Backspace);
    harness.run();
    assert_eq!(harness.state().current_frame().glyphs.len(), 1);
    let tool = harness.state().tool;
    assert!(tool == Tool::Text, "keys typed into text are not shortcuts");
    save_snapshot_if_asked(&mut harness, "editor-text.png");
}

#[test]
fn the_pivot_tool_moves_the_origin_to_a_half_cell() {
    let mut harness = harness(None);
    draw_cells(&mut harness, &ROW[..1]);
    let before = positions(&harness)[0];
    harness.state_mut().tool = Tool::Pivot;
    drag(&mut harness, &[Pos2::new(640.0, 380.0)]);
    let pivot = before - positions(&harness)[0];
    let half_cell = Vec2::new(harness.state().canvas.character_width(), 1.0) / 2.0;
    let steps = (pivot - before) / half_cell;
    let on_half_cells = (steps - steps.round()).abs().max_element() < 1e-3;
    assert!(on_half_cells, "{steps}");
    assert!(pivot.length() > 0.5, "the pivot moved");
    assert!(harness.state().tool == Tool::Select);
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
