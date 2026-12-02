use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui::{
    self, Color32, Key, KeyboardShortcut, Modifiers, PointerButton, Stroke,
};
use engine::glam::Vec2;
use engine::{ArtFrame, Glyph};

use crate::brush::Brush;
use crate::canvas::{Canvas, CanvasView};
use crate::document::Document;
use crate::panels::{self, FrameAction};
use crate::picking::glyph_at;

#[cfg(test)]
mod tests;

const SELECTION_COLOUR: Color32 = Color32::from_rgb(80, 200, 255);
// Dabs along a stroke are at most this fraction of the brush radius apart.
const DAB_SPACING: f32 = 0.5;
const MIN_DAB_SPACING: f32 = 0.1;
// World units left around the glyph centres when art is framed.
const FRAMING_MARGIN: f32 = 1.0;

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Brush,
}

pub struct EditorApp {
    document: Document,
    canvas: Canvas,
    tool: Tool,
    brush: Brush,
    /// The selected glyph's id, so the selection follows it across frames.
    selected: Option<u32>,
    frame: usize,
    playback: Option<Duration>,
    stroke: StrokeState,
    status: String,
    needs_framing: bool,
}

#[derive(Default)]
struct StrokeState {
    count: u32,
    last_dab: Option<Vec2>,
}

impl EditorApp {
    pub fn new(context: &eframe::CreationContext, path: Option<PathBuf>) -> Self {
        let render_state = context
            .wgpu_render_state
            .clone()
            .expect("the editor runs on the wgpu renderer");
        let mut app = Self {
            document: Document::new(),
            canvas: Canvas::new(render_state),
            tool: Tool::Select,
            brush: Brush::default(),
            selected: None,
            frame: 0,
            playback: None,
            stroke: StrokeState::default(),
            status: String::new(),
            needs_framing: true,
        };
        if let Some(path) = path {
            app.open_path(&path);
        }
        app
    }

    fn current_frame(&self) -> &ArtFrame {
        &self.document.frames()[self.frame]
    }

    fn selected_index(&self) -> Option<usize> {
        let id = self.selected?;
        self.current_frame()
            .glyphs
            .iter()
            .position(|glyph| glyph.id == id)
    }

    fn open_path(&mut self, path: &Path) {
        match Document::open(path) {
            Ok(document) => {
                self.replace_document(document);
                self.status = format!("Opened {}", path.display());
            }
            Err(error) => {
                self.status = format!("Cannot open {}: {error:?}", path.display())
            }
        }
    }

    fn replace_document(&mut self, document: Document) {
        self.document = document;
        self.frame = 0;
        self.selected = None;
        self.playback = None;
        self.needs_framing = true;
    }
}

impl eframe::App for EditorApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.handle_shortcuts(ui.ctx());
        self.advance_playback(ui.ctx());
        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::left("tools")
            .default_size(240.0)
            .show(ui, |ui| self.tool_panel(ui));
        egui::Panel::bottom("frames").show(ui, |ui| self.frames_panel(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.canvas_area(ui));
    }
}

impl EditorApp {
    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("New").clicked() && self.may_discard() {
                self.replace_document(Document::new());
                self.status.clear();
            }
            if ui.button("Open").clicked() {
                self.open_dialog();
            }
            if ui.button("Save").clicked() {
                self.save();
            }
            if ui.button("Save as").clicked() {
                self.save_as();
            }
            ui.separator();
            if ui.button("Undo").clicked() {
                self.undo();
            }
            if ui.button("Redo").clicked() {
                self.redo();
            }
            ui.separator();
            ui.label(self.title());
            ui.label(&self.status);
        });
    }

    fn title(&self) -> String {
        let name = self
            .document
            .path
            .as_deref()
            .map_or("Untitled".into(), |path| {
                path.file_name().unwrap_or_default().to_string_lossy()
            });
        let unsaved = if self.document.unsaved { " *" } else { "" };
        format!("{name}{unsaved}")
    }

    fn tool_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tool, Tool::Select, "Select (V)");
            ui.selectable_value(&mut self.tool, Tool::Brush, "Brush (B)");
        });
        ui.separator();
        match self.tool {
            Tool::Brush => panels::brush_settings(ui, &mut self.brush),
            Tool::Select => self.inspector(ui),
        }
        ui.separator();
        ui.label("Right or middle drag pans. Scroll zooms.");
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        let Some(index) = self.selected_index() else {
            ui.label("Click a glyph to select it.");
            return;
        };
        let art_glyph = self.current_frame().glyphs[index];
        let mut glyph = art_glyph.glyph;
        let action = panels::glyph_inspector(ui, art_glyph.id, &mut glyph);
        if action.changed {
            self.document.set_glyph(self.frame, index, glyph);
        }
        if action.copy_to_brush {
            self.brush.character = glyph.character;
            self.brush.colour = glyph.colour;
        }
        if action.delete {
            self.delete_selected();
        }
    }

    fn delete_selected(&mut self) {
        if let Some(index) = self.selected_index() {
            self.document.remove_glyph(self.frame, index);
            self.selected = None;
        }
    }
}

impl EditorApp {
    fn frames_panel(&mut self, ui: &mut egui::Ui) {
        let playing = self.playback.is_some();
        let action =
            panels::frames_bar(ui, self.document.frames(), self.frame, playing);
        if let Some(action) = action {
            self.apply_frame_action(action);
        }
    }

    fn apply_frame_action(&mut self, action: FrameAction) {
        let last = self.document.frames().len() - 1;
        match action {
            FrameAction::Select(index) => self.frame = index,
            FrameAction::Duplicate => {
                self.frame = self.document.duplicate_frame(self.frame)
            }
            FrameAction::Delete => {
                if self.document.remove_frame(self.frame) {
                    self.frame = self.frame.min(last - 1);
                }
            }
            FrameAction::MoveEarlier => {
                self.move_frame_to(self.frame.saturating_sub(1))
            }
            FrameAction::MoveLater => self.move_frame_to((self.frame + 1).min(last)),
            FrameAction::SetDuration(duration) => {
                self.document.set_duration(self.frame, duration);
            }
            FrameAction::TogglePlay => self.toggle_playback(),
        }
    }

    fn move_frame_to(&mut self, index: usize) {
        self.document.move_frame(self.frame, index);
        self.frame = index;
    }

    fn toggle_playback(&mut self) {
        self.playback = match self.playback {
            Some(_) => None,
            None => Some(Duration::ZERO),
        };
    }

    fn advance_playback(&mut self, context: &egui::Context) {
        let Some(elapsed) = self.playback.as_mut() else {
            return;
        };
        *elapsed += Duration::from_secs_f32(context.input(|input| input.stable_dt));
        let frames = self.document.frames();
        while *elapsed >= frames[self.frame].duration {
            *elapsed -= frames[self.frame].duration;
            self.frame = (self.frame + 1) % frames.len();
        }
        context.request_repaint();
    }
}

impl EditorApp {
    fn canvas_area(&mut self, ui: &mut egui::Ui) {
        if self.needs_framing {
            self.frame_art(ui.available_size());
        }
        let glyphs: Vec<Glyph> = self
            .current_frame()
            .glyphs
            .iter()
            .map(|g| g.glyph)
            .collect();
        let view = self.canvas.show(ui, &glyphs);
        match self.tool {
            Tool::Select => self.select_at_click(&view),
            Tool::Brush => self.paint_with_brush(ui, &view),
        }
        self.draw_overlay(ui, &view);
    }

    fn frame_art(&mut self, size: egui::Vec2) {
        self.needs_framing = false;
        let centres = self
            .document
            .frames()
            .iter()
            .flat_map(|frame| &frame.glyphs);
        let points: Vec<Vec2> = centres
            .map(|glyph| glyph.glyph.position.truncate())
            .collect();
        if points.is_empty() {
            return;
        }
        let minimum = points.iter().copied().fold(Vec2::MAX, Vec2::min);
        let maximum = points.iter().copied().fold(Vec2::MIN, Vec2::max);
        let margin = Vec2::splat(FRAMING_MARGIN);
        self.canvas
            .frame_bounds(minimum - margin, maximum + margin, size);
    }

    fn select_at_click(&mut self, view: &CanvasView) {
        if !view.response.clicked_by(PointerButton::Primary) {
            return;
        }
        let width = self.canvas.character_width();
        let picked = view
            .pointer_world()
            .and_then(|point| glyph_at(self.current_frame(), point, width));
        self.selected = picked.map(|index| self.current_frame().glyphs[index].id);
    }

    fn paint_with_brush(&mut self, ui: &egui::Ui, view: &CanvasView) {
        let primary_down = ui.input(|input| input.pointer.primary_down());
        let point = view.pointer_world();
        let (true, Some(point)) = (
            primary_down && view.response.is_pointer_button_down_on(),
            point,
        ) else {
            self.stroke.last_dab = None;
            return;
        };
        if self.stroke.last_dab.is_none() {
            self.stroke.count += 1;
        }
        let spacing = (self.brush.radius * DAB_SPACING).max(MIN_DAB_SPACING);
        let width = self.canvas.character_width();
        for dab in crate::brush::dabs_between(self.stroke.last_dab, point, spacing) {
            self.document.apply_brush(
                self.stroke.count,
                self.frame,
                &self.brush,
                dab,
                width,
            );
        }
        self.stroke.last_dab = Some(point);
    }

    fn draw_overlay(&self, ui: &egui::Ui, view: &CanvasView) {
        let painter = ui.painter_at(view.response.rect);
        let outline = Stroke::new(1.5, SELECTION_COLOUR);
        if let Some(index) = self.selected_index() {
            let glyph = self.current_frame().glyphs[index].glyph;
            let half =
                Vec2::new(self.canvas.character_width(), 1.0) * glyph.scale / 2.0;
            let centre = glyph.position.truncate();
            let corners = [centre - half, centre + half]
                .map(|corner| view.world_to_screen(corner));
            let rect = egui::Rect::from_two_pos(corners[0], corners[1]);
            painter.rect_stroke(rect, 0.0, outline, egui::StrokeKind::Outside);
        }
        if let (Tool::Brush, Some(position)) = (self.tool, view.response.hover_pos()) {
            let radius = view.world_length(self.brush.radius).max(2.0);
            painter.circle_stroke(position, radius, outline);
        }
    }
}

impl EditorApp {
    fn handle_shortcuts(&mut self, context: &egui::Context) {
        let pressed = |modifiers, key| {
            context.input_mut(|input| {
                input.consume_shortcut(&KeyboardShortcut::new(modifiers, key))
            })
        };
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
            || pressed(Modifiers::COMMAND, Key::Y)
        {
            self.redo();
        }
        if pressed(Modifiers::COMMAND, Key::Z) {
            self.undo();
        }
        if pressed(Modifiers::COMMAND, Key::S) {
            self.save();
        }
        if pressed(Modifiers::COMMAND, Key::O) {
            self.open_dialog();
        }
        if !context.egui_wants_keyboard_input() {
            self.handle_plain_keys(context);
        }
    }

    fn handle_plain_keys(&mut self, context: &egui::Context) {
        let pressed = |key| context.input(|input| input.key_pressed(key));
        let last = self.document.frames().len() - 1;
        if pressed(Key::V) {
            self.tool = Tool::Select;
        }
        if pressed(Key::B) {
            self.tool = Tool::Brush;
        }
        if pressed(Key::Delete) {
            self.delete_selected();
        }
        if pressed(Key::Space) {
            self.toggle_playback();
        }
        if pressed(Key::ArrowLeft) {
            self.frame = self.frame.checked_sub(1).unwrap_or(last);
        }
        if pressed(Key::ArrowRight) {
            self.frame = if self.frame == last {
                0
            } else {
                self.frame + 1
            };
        }
    }

    fn undo(&mut self) {
        if self.document.undo() {
            self.clamp_frame();
        }
    }

    fn redo(&mut self) {
        if self.document.redo() {
            self.clamp_frame();
        }
    }

    fn clamp_frame(&mut self) {
        self.frame = self.frame.min(self.document.frames().len() - 1);
    }
}

impl EditorApp {
    fn may_discard(&self) -> bool {
        if !self.document.unsaved {
            return true;
        }
        let answer = rfd::MessageDialog::new()
            .set_title("Unsaved changes")
            .set_description("Discard the unsaved changes?")
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        answer == rfd::MessageDialogResult::Yes
    }

    fn open_dialog(&mut self) {
        if !self.may_discard() {
            return;
        }
        if let Some(path) = art_file_dialog().pick_file() {
            self.open_path(&path);
        }
    }

    fn save(&mut self) {
        match self.document.path.clone() {
            Some(path) => self.save_to(&path),
            None => self.save_as(),
        }
    }

    fn save_as(&mut self) {
        if let Some(path) = art_file_dialog().save_file() {
            self.save_to(&path);
        }
    }

    fn save_to(&mut self, path: &Path) {
        self.status = match self.document.save(path) {
            Ok(()) => format!("Saved {}", path.display()),
            Err(error) => format!("Cannot save {}: {error:?}", path.display()),
        };
    }
}

fn art_file_dialog() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("Glyph art", &["json"])
}
