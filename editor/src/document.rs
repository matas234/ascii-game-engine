use std::path::{Path, PathBuf};
use std::time::Duration;

use engine::glam::Vec2;
use engine::{ArtFrame, ArtGlyph, AssetError, Glyph, GlyphArt};

use crate::brush::{Brush, CellGrid, clear_cell, insert_in_layer_order};
use crate::history::{EditKey, History};
use crate::transform::{self, Selection};

const NEW_FRAME_DURATION: Duration = Duration::from_millis(100);

/// The art being edited: its frames, undo history and file.
pub struct Document {
    frames: Vec<ArtFrame>,
    history: History<Vec<ArtFrame>>,
    next_id: u32,
    pub path: Option<PathBuf>,
    pub unsaved: bool,
}

impl Document {
    pub fn new() -> Self {
        let frame = ArtFrame {
            duration: NEW_FRAME_DURATION,
            glyphs: Vec::new(),
        };
        Self::with_frames(vec![frame], None)
    }

    pub fn open(path: &Path) -> Result<Self, AssetError> {
        let art = GlyphArt::load(path)?;
        Ok(Self::with_frames(
            art.frames().to_vec(),
            Some(path.to_owned()),
        ))
    }

    fn with_frames(frames: Vec<ArtFrame>, path: Option<PathBuf>) -> Self {
        let ids = frames.iter().flat_map(|frame| &frame.glyphs);
        let next_id = ids.map(|art_glyph| art_glyph.id + 1).max().unwrap_or(1);
        Self {
            frames,
            history: History::new(),
            next_id,
            path,
            unsaved: false,
        }
    }

    pub fn save(&mut self, path: &Path) -> Result<(), AssetError> {
        GlyphArt::from_frames(self.frames.clone())?.save(path)?;
        self.path = Some(path.to_owned());
        self.unsaved = false;
        Ok(())
    }

    pub fn frames(&self) -> &[ArtFrame] {
        &self.frames
    }

    fn record(&mut self, key: EditKey) {
        self.history.record(key, &self.frames);
        self.unsaved = true;
    }

    pub fn apply_brush(
        &mut self,
        gesture: u32,
        frame: usize,
        brush: &Brush,
        centre: Vec2,
        character_width: f32,
    ) {
        self.edit_on_grid(gesture, frame, character_width, |frame, grid, next_id| {
            brush.apply(frame, centre, grid, next_id);
        });
    }

    /// Records a step of `gesture`, then edits one frame on its character
    /// grid. New glyphs take ids from the counter it is given.
    fn edit_on_grid(
        &mut self,
        gesture: u32,
        frame: usize,
        character_width: f32,
        edit: impl FnOnce(&mut ArtFrame, CellGrid, &mut u32),
    ) {
        self.record(EditKey::Gesture(gesture));
        let frame = &mut self.frames[frame];
        let grid = CellGrid::for_frame(frame, character_width);
        edit(frame, grid, &mut self.next_id);
    }

    pub fn set_glyph(&mut self, frame: usize, index: usize, glyph: Glyph) {
        self.record(EditKey::Glyph { frame, index });
        self.frames[frame].glyphs[index].glyph = glyph;
    }

    pub fn remove_glyphs(&mut self, frame: usize, ids: &Selection) {
        self.record(EditKey::Single);
        let glyphs = &mut self.frames[frame].glyphs;
        glyphs.retain(|art_glyph| !ids.contains(&art_glyph.id));
    }

    pub fn move_glyphs(
        &mut self,
        gesture: u32,
        frame: usize,
        ids: &Selection,
        delta: Vec2,
    ) {
        self.record(EditKey::Gesture(gesture));
        transform::move_glyphs(&mut self.frames[frame], ids, delta);
    }

    /// Adds glyphs with new ids, each after the others on its layer, and
    /// returns the new ids.
    pub fn insert_glyphs(&mut self, frame: usize, glyphs: &[Glyph]) -> Selection {
        self.record(EditKey::Single);
        let mut ids = Selection::new();
        for &glyph in glyphs {
            let id = self.next_id;
            self.next_id += 1;
            insert_in_layer_order(&mut self.frames[frame], ArtGlyph { id, glyph });
            ids.insert(id);
        }
        ids
    }

    pub fn flip_glyphs(&mut self, frame: usize, ids: &Selection, axis_x: f32) {
        self.record(EditKey::Single);
        transform::flip_glyphs(&mut self.frames[frame], ids, axis_x);
    }

    /// Flips every frame around the pivot, so a character faces the other way.
    pub fn flip_asset(&mut self) {
        self.record(EditKey::Single);
        for frame in &mut self.frames {
            transform::flip_all(frame, 0.0);
        }
    }

    /// Makes `point` the pivot. Positions are stored relative to the pivot, so
    /// every glyph in every frame moves by the opposite amount.
    pub fn move_pivot(&mut self, point: Vec2) {
        self.record(EditKey::Single);
        for frame in &mut self.frames {
            transform::shift_all(frame, -point);
        }
    }

    /// Types `brush.character` into `cell` on the brush's layer.
    pub fn type_character(
        &mut self,
        gesture: u32,
        frame: usize,
        brush: &Brush,
        cell: Vec2,
        character_width: f32,
    ) {
        self.edit_on_grid(gesture, frame, character_width, |frame, grid, next_id| {
            brush.fill_cell(frame, grid, cell, next_id);
        });
    }

    pub fn clear_cell(
        &mut self,
        gesture: u32,
        frame: usize,
        cell: Vec2,
        layer: f32,
        character_width: f32,
    ) {
        self.edit_on_grid(gesture, frame, character_width, |frame, grid, _| {
            clear_cell(frame, grid, cell, layer);
        });
    }

    /// Inserts a copy of the frame after it and returns the copy's index. The
    /// copy keeps the glyph ids, since they are the same glyphs.
    pub fn duplicate_frame(&mut self, index: usize) -> usize {
        self.record(EditKey::Single);
        let copy = self.frames[index].clone();
        self.frames.insert(index + 1, copy);
        index + 1
    }

    /// Removes the frame unless it is the only one, which art cannot lose.
    pub fn remove_frame(&mut self, index: usize) -> bool {
        if self.frames.len() == 1 {
            return false;
        }
        self.record(EditKey::Single);
        self.frames.remove(index);
        true
    }

    pub fn move_frame(&mut self, from: usize, to: usize) {
        if from == to || to >= self.frames.len() {
            return;
        }
        self.record(EditKey::Single);
        let frame = self.frames.remove(from);
        self.frames.insert(to, frame);
    }

    pub fn set_duration(&mut self, index: usize, duration: Duration) {
        self.record(EditKey::Duration(index));
        self.frames[index].duration = duration.max(Duration::from_millis(1));
    }

    pub fn undo(&mut self) -> bool {
        self.restore(|history, frames| history.undo(frames))
    }

    pub fn redo(&mut self) -> bool {
        self.restore(|history, frames| history.redo(frames))
    }

    fn restore(
        &mut self,
        step: impl FnOnce(
            &mut History<Vec<ArtFrame>>,
            Vec<ArtFrame>,
        ) -> Option<Vec<ArtFrame>>,
    ) -> bool {
        let current = std::mem::take(&mut self.frames);
        match step(&mut self.history, current.clone()) {
            Some(frames) => {
                self.frames = frames;
                self.unsaved = true;
                true
            }
            None => {
                self.frames = current;
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use engine::glam::Vec4;

    use super::*;
    use crate::brush::BrushMode;

    fn draw_brush() -> Brush {
        Brush {
            mode: BrushMode::Draw,
            radius: 0.0,
            ..Brush::default()
        }
    }

    fn document_with_glyph() -> Document {
        let mut document = Document::new();
        document.apply_brush(1, 0, &draw_brush(), Vec2::ZERO, 0.5);
        document
    }

    #[test]
    fn a_stroke_undoes_in_one_step() {
        let mut document = Document::new();
        for x in [0.0, 1.0, 2.0] {
            document.apply_brush(7, 0, &draw_brush(), Vec2::new(x, 0.0), 0.5);
        }
        assert_eq!(document.frames()[0].glyphs.len(), 3);
        assert!(document.undo());
        assert!(document.frames()[0].glyphs.is_empty());
        assert!(document.redo());
        assert_eq!(document.frames()[0].glyphs.len(), 3);
    }

    #[test]
    fn new_glyphs_get_ids_no_frame_uses() {
        let mut document = document_with_glyph();
        let copy = document.duplicate_frame(0);
        document.apply_brush(2, 0, &draw_brush(), Vec2::new(3.0, 0.0), 0.5);
        document.apply_brush(3, copy, &draw_brush(), Vec2::new(6.0, 0.0), 0.5);
        let ids: Vec<u32> = document.frames()[copy]
            .glyphs
            .iter()
            .map(|g| g.id)
            .collect();
        assert_eq!(ids, [1, 3]);
    }

    #[test]
    fn pasted_glyphs_get_new_ids_and_keep_layer_order() {
        let mut document = document_with_glyph();
        let high = Glyph::new('h', Vec2::ZERO.extend(2.0), Vec4::ONE);
        let low = Glyph::new('l', Vec2::ONE.extend(0.0), Vec4::ONE);
        let ids = document.insert_glyphs(0, &[high, low]);
        assert_eq!(ids, [2, 3].into_iter().collect());
        let order: String = document.frames()[0]
            .glyphs
            .iter()
            .map(|glyph| glyph.glyph.character)
            .collect();
        assert_eq!(order, "#lh");
    }

    #[test]
    fn moving_the_pivot_moves_every_frame_the_other_way() {
        let mut document = document_with_glyph();
        document.duplicate_frame(0);
        document.move_pivot(Vec2::new(1.0, -2.0));
        for frame in document.frames() {
            let position = frame.glyphs[0].glyph.position.truncate();
            assert_eq!(position, Vec2::new(-1.0, 2.0));
        }
    }

    #[test]
    fn flipping_the_asset_mirrors_every_frame_around_the_pivot() {
        let mut document = Document::new();
        let slash = Brush {
            character: '/',
            ..draw_brush()
        };
        document.apply_brush(1, 0, &slash, Vec2::new(1.0, 0.0), 0.5);
        document.duplicate_frame(0);
        document.flip_asset();
        for frame in document.frames() {
            let glyph = frame.glyphs[0].glyph;
            assert_eq!((glyph.character, glyph.position.x), ('\\', -1.0));
        }
    }

    #[test]
    fn typing_and_clearing_a_cell_is_one_undo_step() {
        let mut document = Document::new();
        let brush = Brush {
            character: 'a',
            ..draw_brush()
        };
        document.type_character(4, 0, &brush, Vec2::ZERO, 0.5);
        document.type_character(4, 0, &brush, Vec2::new(0.5, 0.0), 0.5);
        document.clear_cell(4, 0, Vec2::ZERO, 0.0, 0.5);
        assert_eq!(document.frames()[0].glyphs.len(), 1);
        assert!(document.undo());
        assert!(document.frames()[0].glyphs.is_empty());
    }

    #[test]
    fn frames_are_duplicated_moved_and_removed() {
        let mut document = document_with_glyph();
        document.duplicate_frame(0);
        document.set_duration(1, Duration::from_millis(250));
        document.move_frame(1, 0);
        assert_eq!(document.frames()[0].duration, Duration::from_millis(250));
        assert!(document.remove_frame(0));
        assert!(!document.remove_frame(0), "the last frame stays");
    }

    #[test]
    fn saved_art_loads_back_the_same() {
        let mut document = document_with_glyph();
        let mut glyph = document.frames()[0].glyphs[0].glyph;
        glyph.colour = Vec4::new(1.0, 0.0, 0.0, 1.0);
        document.set_glyph(0, 0, glyph);
        let path = std::env::temp_dir().join("editor-document-test.json");
        document.save(&path).unwrap();
        assert!(!document.unsaved);
        let loaded = Document::open(&path).unwrap();
        assert_eq!(loaded.frames()[0].glyphs[0].glyph.colour, glyph.colour);
        std::fs::remove_file(path).unwrap();
    }
}
