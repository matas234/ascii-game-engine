use std::time::Duration;

use eframe::egui::{self, TextEdit};
use engine::glam::Vec4;
use engine::{ArtFrame, Glyph};

use crate::brush::{Brush, BrushMode, set_colour};

const MAX_BRUSH_RADIUS: f32 = 20.0;
const MAX_GLOW: f32 = 4.0;
const MAX_FRAME_MS: u64 = 10_000;

/// What the user asked for in the glyph inspector.
#[derive(Default)]
pub struct InspectorAction {
    pub changed: bool,
    pub copy_to_brush: bool,
}

pub enum FrameAction {
    Select(usize),
    Duplicate,
    Delete,
    MoveEarlier,
    MoveLater,
    SetDuration(Duration),
    TogglePlay,
}

/// A text box holding one character, named by the widget `label`. Typing
/// replaces it with the last character typed.
pub fn character_field(
    ui: &mut egui::Ui,
    label: egui::Id,
    character: &mut char,
) -> bool {
    let mut text = character.to_string();
    let field = TextEdit::singleline(&mut text).desired_width(32.0);
    let response = ui.add(field).labelled_by(label);
    let typed = text.chars().last().filter(|typed| typed != character);
    match typed {
        Some(typed) if response.changed() => {
            *character = typed;
            true
        }
        _ => false,
    }
}

/// A colour button for linear RGBA, the space glyph colours are stored in.
pub fn colour_button(ui: &mut egui::Ui, colour: &mut Vec4) -> bool {
    let mut channels = colour.to_array();
    let changed = ui
        .color_edit_button_rgba_unmultiplied(&mut channels)
        .changed();
    *colour = Vec4::from_array(channels);
    changed
}

pub fn brush_settings(ui: &mut egui::Ui, brush: &mut Brush) {
    ui.horizontal(|ui| {
        ui.selectable_value(&mut brush.mode, BrushMode::Paint, "Paint");
        ui.selectable_value(&mut brush.mode, BrushMode::Draw, "Draw");
        ui.selectable_value(&mut brush.mode, BrushMode::Erase, "Erase");
    });
    ui.label(mode_hint(brush.mode));
    ui.add(egui::Slider::new(&mut brush.radius, 0.0..=MAX_BRUSH_RADIUS).text("radius"));
    if brush.mode == BrushMode::Erase {
        return;
    }
    ui.horizontal(|ui| {
        let label = ui.checkbox(&mut brush.sets_character, "Character").id;
        character_field(ui, label, &mut brush.character);
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut brush.sets_colour, "Colour");
        colour_button(ui, &mut brush.colour);
    });
    if brush.mode == BrushMode::Draw {
        layer_field(ui, &mut brush.layer);
    }
}

/// The Text tool types in the brush's colour onto the brush's layer.
pub fn text_settings(ui: &mut egui::Ui, brush: &mut Brush) {
    ui.label("Click a cell, then type. Enter starts a new line and Esc stops.");
    ui.horizontal(|ui| {
        ui.label("Colour");
        colour_button(ui, &mut brush.colour);
    });
    layer_field(ui, &mut brush.layer);
}

fn layer_field(ui: &mut egui::Ui, layer: &mut f32) {
    ui.horizontal(|ui| {
        let label = ui.label("Layer (z)").id;
        let field = egui::DragValue::new(layer).speed(0.1);
        ui.add(field).labelled_by(label);
    });
}

fn mode_hint(mode: BrushMode) -> &'static str {
    match mode {
        BrushMode::Paint => "Changes glyphs under the brush.",
        BrushMode::Draw => "Fills cells on one layer, adding glyphs.",
        BrushMode::Erase => "Removes glyphs under the brush.",
    }
}

pub fn glyph_inspector(
    ui: &mut egui::Ui,
    id: u32,
    glyph: &mut Glyph,
) -> InspectorAction {
    let mut action = InspectorAction::default();
    ui.label(format!("Glyph {id}, layer {}", glyph.position.z));
    ui.horizontal(|ui| {
        let label = ui.label("Character").id;
        action.changed |= character_field(ui, label, &mut glyph.character);
    });
    ui.horizontal(|ui| {
        ui.label("Colour");
        let mut colour = glyph.colour;
        if colour_button(ui, &mut colour) {
            set_colour(glyph, colour);
            action.changed = true;
        }
    });
    let glow = egui::Slider::new(&mut glyph.glow, 0.0..=MAX_GLOW).text("glow");
    action.changed |= ui.add(glow).changed();
    action.copy_to_brush = ui.button("Use in brush").clicked();
    action
}

pub fn frames_bar(
    ui: &mut egui::Ui,
    frames: &[ArtFrame],
    current: usize,
    playing: bool,
) -> Option<FrameAction> {
    let buttons = ui.horizontal(|ui| {
        frame_buttons(ui, playing).or(duration_field(ui, frames[current].duration))
    });
    frame_strip(ui, frames.len(), current).or(buttons.inner)
}

fn frame_buttons(ui: &mut egui::Ui, playing: bool) -> Option<FrameAction> {
    let play_label = if playing { "Stop" } else { "Play" };
    let buttons = [
        (play_label, FrameAction::TogglePlay),
        ("Duplicate", FrameAction::Duplicate),
        ("Delete", FrameAction::Delete),
        ("Move earlier", FrameAction::MoveEarlier),
        ("Move later", FrameAction::MoveLater),
    ];
    let mut action = None;
    for (label, button_action) in buttons {
        if ui.button(label).clicked() {
            action = Some(button_action);
        }
    }
    action
}

fn duration_field(ui: &mut egui::Ui, duration: Duration) -> Option<FrameAction> {
    let mut milliseconds = duration.as_millis() as u64;
    let label = ui.label("Duration").id;
    let field = egui::DragValue::new(&mut milliseconds)
        .range(1..=MAX_FRAME_MS)
        .suffix(" ms");
    let changed = ui.add(field).labelled_by(label).changed();
    changed.then(|| FrameAction::SetDuration(Duration::from_millis(milliseconds)))
}

fn frame_strip(ui: &mut egui::Ui, count: usize, current: usize) -> Option<FrameAction> {
    let mut action = None;
    egui::ScrollArea::horizontal().show(ui, |ui| {
        ui.horizontal(|ui| {
            for index in 0..count {
                let label = (index + 1).to_string();
                if ui.selectable_label(index == current, label).clicked() {
                    action = Some(FrameAction::Select(index));
                }
            }
        });
    });
    action
}
