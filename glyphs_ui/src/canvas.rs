use bevy::math::{IVec2, ivec2};

use super::panel::Frame;
use super::stack::Direction;
use glyphs::picture::Ink;
use glyphs::picture::Rect;

/// The cells of one panel. A cell holds one character, so nothing can overlap.
#[derive(Default)]
pub(super) struct Canvas {
    size: IVec2,
    cells: Vec<Option<(char, Ink)>>,
}

/// A straight line, one cell thick.
pub(super) struct Rule {
    pub area: Rect,
    pub direction: Direction,
}

const UP: usize = 1;
const DOWN: usize = 2;
const LEFT: usize = 4;
const RIGHT: usize = 8;

/// The line characters of a frame. The bits of the index say which sides a character
/// reaches.
#[derive(Clone, Copy)]
pub(super) struct Lines([char; 16]);

impl From<Frame> for Lines {
    fn from(frame: Frame) -> Self {
        Self(match frame {
            Frame::None | Frame::Single => [
                ' ', '│', '│', '│', '─', '┘', '┐', '┤', '─', '└', '┌', '├', '─', '┴',
                '┬', '┼',
            ],
            Frame::Double => [
                ' ', '║', '║', '║', '═', '╝', '╗', '╣', '═', '╚', '╔', '╠', '═', '╩',
                '╦', '╬',
            ],
            Frame::Heavy => [
                ' ', '┃', '┃', '┃', '━', '┛', '┓', '┫', '━', '┗', '┏', '┣', '━', '┻',
                '┳', '╋',
            ],
            Frame::Ascii => [
                ' ', '|', '|', '|', '-', '+', '+', '+', '-', '+', '+', '+', '-', '+',
                '+', '+',
            ],
        })
    }
}

impl Lines {
    /// The sides a character reaches, if it is one of these lines. The last match is
    /// the one that reaches both ways.
    fn sides(&self, character: char) -> Option<usize> {
        let found = self.0.iter().rposition(|&line| line == character)?;
        (found > 0).then_some(found)
    }
}

impl Canvas {
    pub fn reset(&mut self, size: IVec2) {
        self.size = size.max(IVec2::ZERO);
        self.cells.clear();
        self.cells
            .resize(self.size.element_product() as usize, None);
    }

    pub fn put(&mut self, at: IVec2, character: char, ink: Ink, clip: &Rect) {
        if !clip.contains(at) {
            return;
        }
        if let Some(cell) = self.cell(at) {
            *cell = Some((character, ink));
        }
    }

    pub fn write(&mut self, from: IVec2, text: &str, ink: Ink, clip: &Rect) {
        for (column, character) in (0..).zip(text.chars()) {
            self.put(from + ivec2(column, 0), character, ink, clip);
        }
    }

    /// The line around the whole canvas.
    pub fn frame(&mut self, lines: &Lines, ink: Ink) {
        let last = self.size - 1;
        let reaches = |side: bool, bit: usize| if side { bit } else { 0 };
        let all = Rect::at(IVec2::ZERO, self.size);
        for at in self.places() {
            let on_side = at.x == 0 || at.x == last.x;
            let on_row = at.y == 0 || at.y == last.y;
            if !on_side && !on_row {
                continue;
            }
            let sides = reaches(on_side && at.y > 0, UP)
                | reaches(on_side && at.y < last.y, DOWN)
                | reaches(on_row && at.x > 0, LEFT)
                | reaches(on_row && at.x < last.x, RIGHT);
            self.put(at, lines.0[sides], ink, &all);
        }
    }

    /// A straight line of cells, one wide.
    pub fn rule(&mut self, rule: &Rule, lines: &Lines, ink: Ink) {
        let sides = match rule.direction {
            Direction::Row => LEFT | RIGHT,
            Direction::Column => UP | DOWN,
        };
        let area = &rule.area;
        for y in area.low.y..area.high.y {
            for x in area.low.x..area.high.x {
                self.put(ivec2(x, y), lines.0[sides], ink, area);
            }
        }
    }

    /// Joins a rule to the lines at its ends, as in `├──┤`. A rule reaches over one
    /// empty cell to get to a line, such as the padding of a frame.
    pub fn join_ends(&mut self, rule: &Rule, lines: &Lines, ink: Ink) {
        let (step, forward, back) = match rule.direction {
            Direction::Row => (ivec2(1, 0), RIGHT, LEFT),
            Direction::Column => (ivec2(0, 1), DOWN, UP),
        };
        self.join(rule.area.low, -step, (forward, back), lines, ink);
        self.join(rule.area.high - 1, step, (back, forward), lines, ink);
    }

    /// `inward` is the side of a line beyond the end that faces the rule.
    fn join(
        &mut self,
        end: IVec2,
        step: IVec2,
        (inward, outward): (usize, usize),
        lines: &Lines,
        ink: Ink,
    ) {
        let (beside, beyond) = (end + step, end + step * 2);
        if self.add_side(beside, inward, lines) {
            return;
        }
        let is_empty = matches!(self.cell(beside), Some(None));
        if is_empty && self.add_side(beyond, inward, lines) {
            let all = Rect::at(IVec2::ZERO, self.size);
            self.put(beside, lines.0[inward | outward], ink, &all);
        }
    }

    /// Makes a line reach one more side. Does nothing if there is no line.
    fn add_side(&mut self, at: IVec2, side: usize, lines: &Lines) -> bool {
        let Some(Some((character, _))) = self.cell(at) else {
            return false;
        };
        let Some(sides) = lines.sides(*character) else {
            return false;
        };
        *character = lines.0[sides | side];
        true
    }

    /// Every cell with ink in it.
    pub fn inked(&self) -> impl Iterator<Item = (IVec2, char, Ink)> {
        let cells = self.places().zip(&self.cells);
        cells.filter_map(|(at, cell)| {
            let (character, ink) = (*cell)?;
            (!character.is_whitespace()).then_some((at, character, ink))
        })
    }

    fn places(&self) -> impl Iterator<Item = IVec2> + use<> {
        let IVec2 {
            x: width,
            y: height,
        } = self.size;
        (0..height).flat_map(move |y| (0..width).map(move |x| ivec2(x, y)))
    }

    fn cell(&mut self, at: IVec2) -> Option<&mut Option<(char, Ink)>> {
        let is_inside = Rect::at(IVec2::ZERO, self.size).contains(at);
        let index = at.y * self.size.x + at.x;
        is_inside.then(|| &mut self.cells[index as usize])
    }
}

#[cfg(test)]
impl Canvas {
    /// The canvas as a terminal would show it.
    pub fn rows(&self) -> Vec<String> {
        let character = |cell: &Option<(char, Ink)>| cell.map_or(' ', |(c, _)| c);
        self.cells
            .chunks(self.size.x.max(1) as usize)
            .map(|row| row.iter().map(character).collect())
            .collect()
    }
}
