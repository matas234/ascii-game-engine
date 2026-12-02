use eframe::egui::{self, Color32, PointerButton, Rect, Stroke, StrokeKind};
use engine::glam::Vec2;

use super::{EditorApp, SELECTION_COLOUR};
use crate::canvas::CanvasView;
use crate::panels;
use crate::picking::glyph_at;
use crate::transform;

// Past this many, the selection shows as one box instead of an outline each.
const MAX_OUTLINED_GLYPHS: usize = 2000;
const BOX_FILL: Color32 = Color32::from_rgba_premultiplied(16, 40, 51, 40);

/// What a drag with the select tool is doing.
#[derive(Clone, Copy, Debug)]
pub(super) enum SelectDrag {
    None,
    /// Drawing a selection box between two world points.
    Box {
        start: Vec2,
        end: Vec2,
    },
    /// Moving the selection. `moved` is how far it has gone so far.
    Move {
        start: Vec2,
        moved: Vec2,
        gesture: u32,
    },
}

impl EditorApp {
    pub(super) fn use_select_tool(&mut self, ui: &egui::Ui, view: &CanvasView) {
        let response = &view.response;
        let (shift, alt) =
            ui.input(|input| (input.modifiers.shift, input.modifiers.alt));
        if response.clicked_by(PointerButton::Primary) {
            self.select_at(view.pointer_world(), shift);
        }
        if response.drag_started_by(PointerButton::Primary) {
            let origin = ui.input(|input| input.pointer.press_origin());
            let start = origin.map(|position| view.screen_to_world(position));
            self.start_select_drag(start, shift);
        }
        if response.dragged_by(PointerButton::Primary) {
            let pointer = response.interact_pointer_pos();
            let point = pointer.map(|position| view.screen_to_world(position));
            self.continue_select_drag(point, alt);
        }
        if response.drag_stopped_by(PointerButton::Primary) {
            self.finish_select_drag(shift);
        }
    }

    fn glyph_id_at(&self, point: Vec2) -> Option<u32> {
        let frame = self.current_frame();
        let index = glyph_at(frame, point, self.canvas.character_width())?;
        Some(frame.glyphs[index].id)
    }

    /// Selects the clicked glyph. With shift, adds or removes it instead.
    fn select_at(&mut self, point: Option<Vec2>, shift: bool) {
        let picked = point.and_then(|point| self.glyph_id_at(point));
        match (picked, shift) {
            (Some(id), true) => {
                if !self.selection.remove(&id) {
                    self.selection.insert(id);
                }
            }
            (None, true) => {}
            (picked, false) => self.selection = picked.into_iter().collect(),
        }
    }

    /// A drag that starts on a glyph moves the selection, with that glyph in
    /// it. Elsewhere it draws a selection box.
    fn start_select_drag(&mut self, start: Option<Vec2>, shift: bool) {
        let Some(start) = start else {
            return;
        };
        let Some(id) = self.glyph_id_at(start) else {
            self.select_drag = SelectDrag::Box { start, end: start };
            return;
        };
        if !self.selection.contains(&id) {
            if !shift {
                self.selection.clear();
            }
            self.selection.insert(id);
        }
        self.select_drag = SelectDrag::Move {
            start,
            moved: Vec2::ZERO,
            gesture: self.next_gesture(),
        };
    }

    fn continue_select_drag(&mut self, point: Option<Vec2>, free: bool) {
        let Some(point) = point else {
            return;
        };
        match self.select_drag {
            SelectDrag::Box { start, .. } => {
                self.select_drag = SelectDrag::Box { start, end: point };
            }
            SelectDrag::Move {
                start,
                moved,
                gesture,
            } => self.drag_selection(start, moved, gesture, point - start, free),
            SelectDrag::None => {}
        }
    }

    /// Moves the selection to `offset` from where the drag started, in whole
    /// cells unless `free`, so art stays on its grid.
    fn drag_selection(
        &mut self,
        start: Vec2,
        moved: Vec2,
        gesture: u32,
        offset: Vec2,
        free: bool,
    ) {
        let cell = Vec2::new(self.canvas.character_width(), 1.0);
        let target = if free {
            offset
        } else {
            (offset / cell).round() * cell
        };
        if target != moved {
            let delta = target - moved;
            let frame = self.frame;
            self.document
                .move_glyphs(gesture, frame, &self.selection, delta);
        }
        self.select_drag = SelectDrag::Move {
            start,
            moved: target,
            gesture,
        };
    }

    fn finish_select_drag(&mut self, shift: bool) {
        if let SelectDrag::Box { start, end } = self.select_drag {
            let boxed = transform::ids_in_box(self.current_frame(), start, end);
            if !shift {
                self.selection.clear();
            }
            self.selection.extend(boxed);
        }
        self.select_drag = SelectDrag::None;
    }

    pub(super) fn select_all(&mut self) {
        let glyphs = &self.current_frame().glyphs;
        self.selection = glyphs.iter().map(|art_glyph| art_glyph.id).collect();
    }

    pub(super) fn delete_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        self.document.remove_glyphs(self.frame, &self.selection);
        self.selection.clear();
    }

    /// Flips the selection left to right in place, around its middle.
    pub(super) fn flip_selection(&mut self) {
        let Some((minimum, maximum)) =
            transform::bounds(self.current_frame(), &self.selection)
        else {
            return;
        };
        let axis_x = (minimum.x + maximum.x) / 2.0;
        self.document
            .flip_glyphs(self.frame, &self.selection, axis_x);
    }
}

impl EditorApp {
    pub(super) fn select_panel(&mut self, ui: &mut egui::Ui) {
        match self.selection.len() {
            0 => {
                ui.label("Click a glyph or drag a box to select. Shift adds.");
                return;
            }
            1 => self.inspector(ui),
            count => {
                ui.label(format!("{count} glyphs selected"));
            }
        }
        ui.horizontal(|ui| {
            if ui.button("Flip (H)").clicked() {
                self.flip_selection();
            }
            if ui.button("Delete").clicked() {
                self.delete_selection();
            }
        });
        ui.label("Drag to move by whole cells, or with Alt held to move freely.");
        ui.label("Ctrl+C, Ctrl+X and Ctrl+V copy, cut and paste.");
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        let Some(&id) = self.selection.first() else {
            return;
        };
        let glyphs = &self.current_frame().glyphs;
        let Some(index) = glyphs.iter().position(|glyph| glyph.id == id) else {
            ui.label("The selected glyph is not in this frame.");
            return;
        };
        let mut glyph = glyphs[index].glyph;
        let action = panels::glyph_inspector(ui, id, &mut glyph);
        if action.changed {
            self.document.set_glyph(self.frame, index, glyph);
        }
        if action.copy_to_brush {
            self.brush.character = glyph.character;
            self.brush.colour = glyph.colour;
        }
    }

    pub(super) fn draw_selection(&self, painter: &egui::Painter, view: &CanvasView) {
        let stroke = Stroke::new(1.5, SELECTION_COLOUR);
        if self.selection.len() <= MAX_OUTLINED_GLYPHS {
            let glyphs = &self.current_frame().glyphs;
            let selected = glyphs
                .iter()
                .filter(|art_glyph| self.selection.contains(&art_glyph.id));
            for art_glyph in selected {
                let glyph = art_glyph.glyph;
                let rect = self.cell_rect(view, glyph.position.truncate(), glyph.scale);
                painter.rect_stroke(rect, 0.0, stroke, StrokeKind::Outside);
            }
        } else if let Some((minimum, maximum)) =
            transform::bounds(self.current_frame(), &self.selection)
        {
            let corners = [minimum, maximum].map(|corner| view.world_to_screen(corner));
            let rect = Rect::from_two_pos(corners[0], corners[1]);
            painter.rect_stroke(rect, 0.0, stroke, StrokeKind::Outside);
        }
        if let SelectDrag::Box { start, end } = self.select_drag {
            let rect = Rect::from_two_pos(
                view.world_to_screen(start),
                view.world_to_screen(end),
            );
            painter.rect(rect, 0.0, BOX_FILL, stroke, StrokeKind::Inside);
        }
    }
}
