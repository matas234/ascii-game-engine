use std::time::Duration;

use eframe::egui::{self, Event};
use engine::{ArtFrame, ArtGlyph, Glyph, GlyphArt};

use super::EditorApp;
use crate::transform;

impl EditorApp {
    /// egui reports Ctrl+C, Ctrl+X and Ctrl+V as copy, cut and paste events,
    /// not as key presses.
    pub(super) fn handle_clipboard(&mut self, context: &egui::Context) {
        if context.egui_wants_keyboard_input() || self.text_cursor.is_some() {
            return;
        }
        let events = context.input(|input| input.events.clone());
        for event in events {
            match event {
                Event::Copy => self.copy_selection(context),
                Event::Cut => {
                    self.copy_selection(context);
                    self.delete_selection();
                }
                Event::Paste(text) => self.paste(&text),
                _ => {}
            }
        }
    }

    fn copy_selection(&mut self, context: &egui::Context) {
        let glyphs = transform::copy_glyphs(self.current_frame(), &self.selection);
        let Some(json) = clipboard_json(&glyphs) else {
            return;
        };
        context.copy_text(json);
        self.status = format!("Copied {} glyphs", glyphs.len());
    }

    /// Pastes glyph art from the clipboard into the cell under the pointer, or
    /// in the middle of the view, and selects it.
    fn paste(&mut self, text: &str) {
        let Ok(art) = GlyphArt::parse(text) else {
            self.status = "The clipboard holds no glyph art".to_owned();
            return;
        };
        let point = self.pointer_world.unwrap_or(self.canvas.camera.centre);
        let target = self.grid().nearest_cell(point).extend(0.0);
        let glyphs: Vec<Glyph> = art.frames()[0]
            .glyphs
            .iter()
            .map(|art_glyph| Glyph {
                position: art_glyph.glyph.position + target,
                ..art_glyph.glyph
            })
            .collect();
        self.selection = self.document.insert_glyphs(self.frame, &glyphs);
        self.status = format!("Pasted {} glyphs", glyphs.len());
    }
}

/// The glyphs as a one-frame asset, so the clipboard holds the asset format
/// and art can be pasted between editors.
fn clipboard_json(glyphs: &[Glyph]) -> Option<String> {
    if glyphs.is_empty() {
        return None;
    }
    let glyphs = glyphs
        .iter()
        .zip(1..)
        .map(|(&glyph, id)| ArtGlyph { id, glyph })
        .collect();
    let frame = ArtFrame {
        duration: Duration::from_millis(100),
        glyphs,
    };
    let art = GlyphArt::from_frames(vec![frame]).ok()?;
    Some(art.to_json())
}
