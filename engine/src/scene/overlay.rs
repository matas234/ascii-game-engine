use glam::{Vec2, Vec3};

use crate::glyph::CellSize;

/// Text over the finished picture, such as dialogue and health. Emptied before
/// every frame.
#[derive(Debug, Default)]
pub struct Overlay {
    glyphs: Vec<OverlayGlyph>,
    size: [u32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: CellSize,
    /// Linear RGB.
    pub colour: Vec3,
    pub glow: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OverlayGlyph {
    pub character: char,
    /// The middle of the cell, in pixels from the top left.
    pub position: Vec2,
    pub style: TextStyle,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            size: CellSize::Regular,
            colour: Vec3::ONE,
            glow: 0.0,
        }
    }
}

impl Overlay {
    /// Writes text with its top left corner at `corner`, in pixels. A line break
    /// starts a new row.
    pub fn text(&mut self, corner: Vec2, text: &str, style: TextStyle) {
        let [width, height] = style.size.pixels().map(|side| side as f32);
        let cell = Vec2::new(width, height);
        let rows = text.lines().enumerate();
        let cells = rows.flat_map(|(row, line)| {
            let characters = line.chars().enumerate();
            characters.map(move |(column, character)| (row, column, character))
        });
        let placed = cells
            .filter(|(_, _, character)| !character.is_whitespace())
            .map(|(row, column, character)| OverlayGlyph {
                character,
                position: corner.round()
                    + cell * (Vec2::new(column as f32, row as f32) + 0.5),
                style,
            });
        self.glyphs.extend(placed);
    }

    /// Writes text centred on `middle`.
    pub fn centred_text(&mut self, middle: Vec2, text: &str, style: TextStyle) {
        let [width, height] = style.size.pixels().map(|side| side as f32);
        let columns = text.lines().map(|line| line.chars().count()).max();
        let rows = text.lines().count();
        let size = Vec2::new(columns.unwrap_or(0) as f32 * width, rows as f32 * height);
        self.text(middle - size / 2.0, text, style);
    }

    /// The size of the screen in pixels.
    pub fn size(&self) -> Vec2 {
        Vec2::new(self.size[0] as f32, self.size[1] as f32)
    }

    pub(crate) fn begin_frame(&mut self, size: [u32; 2]) {
        self.glyphs.clear();
        self.size = size;
    }

    pub(crate) fn glyphs(&self) -> &[OverlayGlyph] {
        &self.glyphs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_fills_cells_and_skips_spaces() {
        let mut overlay = Overlay::default();
        overlay.text(Vec2::ZERO, "a b\nc", TextStyle::default());
        let [width, height] = CellSize::Regular.pixels().map(|side| side as f32);
        let at: Vec<Vec2> = overlay.glyphs().iter().map(|g| g.position).collect();
        let cell = |column: f32, row: f32| Vec2::new(width * column, height * row);
        assert_eq!(at, [cell(0.5, 0.5), cell(2.5, 0.5), cell(0.5, 1.5)]);
    }
}
