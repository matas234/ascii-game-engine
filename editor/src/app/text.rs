use eframe::egui::{self, Color32, Event, Key, PointerButton, Stroke, StrokeKind};
use engine::glam::Vec2;

use super::EditorApp;
use crate::brush::{Brush, BrushMode};
use crate::canvas::CanvasView;

const CURSOR_COLOUR: Color32 = Color32::from_rgb(120, 255, 140);

/// Where the next typed character goes. Enter returns to `line_start_x`, one
/// row down. Everything typed from one click is one undo step.
#[derive(Clone, Copy, Debug)]
pub(super) struct TextCursor {
    cell: Vec2,
    line_start_x: f32,
    gesture: u32,
}

impl EditorApp {
    pub(super) fn use_text_tool(&mut self, ui: &egui::Ui, view: &CanvasView) {
        if view.response.clicked_by(PointerButton::Primary) {
            self.place_text_cursor(view.pointer_world());
        }
        if self.text_cursor.is_none() || ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let events = ui.input(|input| input.events.clone());
        for event in events {
            self.handle_text_event(event);
        }
    }

    fn place_text_cursor(&mut self, point: Option<Vec2>) {
        let Some(point) = point else {
            return;
        };
        let cell = self.grid().nearest_cell(point);
        self.text_cursor = Some(TextCursor {
            cell,
            line_start_x: cell.x,
            gesture: self.next_gesture(),
        });
    }

    fn handle_text_event(&mut self, event: Event) {
        match event {
            Event::Text(text) => text
                .chars()
                .for_each(|character| self.type_character(character)),
            Event::Key {
                key, pressed: true, ..
            } => self.handle_text_key(key),
            _ => {}
        }
    }

    fn handle_text_key(&mut self, key: Key) {
        let width = self.canvas.character_width();
        let Some(cursor) = self.text_cursor.as_mut() else {
            return;
        };
        match key {
            Key::Enter => {
                cursor.cell = Vec2::new(cursor.line_start_x, cursor.cell.y - 1.0)
            }
            Key::Backspace => {
                cursor.cell.x -= width;
                let cursor = *cursor;
                let layer = self.brush.layer;
                self.document.clear_cell(
                    cursor.gesture,
                    self.frame,
                    cursor.cell,
                    layer,
                    width,
                );
            }
            Key::Escape => self.text_cursor = None,
            _ => {}
        }
    }

    /// Types into the cursor's cell on the brush's layer, in the brush's
    /// colour, and moves one cell right. A space clears the cell.
    fn type_character(&mut self, character: char) {
        let Some(cursor) = self.text_cursor else {
            return;
        };
        let width = self.canvas.character_width();
        if character == ' ' {
            let layer = self.brush.layer;
            self.document.clear_cell(
                cursor.gesture,
                self.frame,
                cursor.cell,
                layer,
                width,
            );
        } else {
            let brush = self.typing_brush(character);
            self.document.type_character(
                cursor.gesture,
                self.frame,
                &brush,
                cursor.cell,
                width,
            );
        }
        if let Some(cursor) = self.text_cursor.as_mut() {
            cursor.cell.x += width;
        }
    }

    fn typing_brush(&self, character: char) -> Brush {
        Brush {
            mode: BrushMode::Draw,
            radius: 0.0,
            character,
            colour: self.brush.colour,
            sets_character: true,
            sets_colour: true,
            layer: self.brush.layer,
        }
    }

    pub(super) fn draw_text_cursor(&self, painter: &egui::Painter, view: &CanvasView) {
        let Some(cursor) = self.text_cursor else {
            return;
        };
        let rect = self.cell_rect(view, cursor.cell, 1.0);
        let stroke = Stroke::new(1.5, CURSOR_COLOUR);
        painter.rect_stroke(rect, 0.0, stroke, StrokeKind::Outside);
    }
}
