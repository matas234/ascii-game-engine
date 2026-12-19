/// How long something is along one side, in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    /// As long as its contents.
    Fit,
    Cells(u16),
    /// A part of the room that others leave, by weight. Never shorter than `Fit`.
    Share(u16),
}

impl Length {
    /// All the room there is, split evenly with others that want it too.
    pub const FILL: Self = Self::Share(1);
}

impl From<u16> for Length {
    fn from(cells: u16) -> Self {
        Self::Cells(cells)
    }
}

/// Where the widgets of a row stand from top to bottom, or of a column from left to
/// right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// Every widget takes up the whole width, so that `space` can push things to the
    /// far side.
    #[default]
    Stretch,
    Start,
    Middle,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Direction {
    Row,
    Column,
}

impl Direction {
    /// The index of the side that widgets follow each other along.
    pub fn axis(self) -> usize {
        self as usize
    }
}

/// Widgets side by side or below each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    pub(super) direction: Direction,
    pub(super) gap: u16,
    pub(super) align: Align,
    pub(super) size: [Length; 2],
}

impl Stack {
    pub const fn row() -> Self {
        Self::towards(Direction::Row)
    }

    pub const fn column() -> Self {
        Self::towards(Direction::Column)
    }

    const fn towards(direction: Direction) -> Self {
        Self {
            direction,
            gap: 0,
            align: Align::Stretch,
            size: [Length::Fit; 2],
        }
    }

    /// Leaves empty cells between widgets.
    pub fn gap(self, gap: u16) -> Self {
        Self { gap, ..self }
    }

    pub fn aligned(self, align: Align) -> Self {
        Self { align, ..self }
    }

    pub fn wide(mut self, width: impl Into<Length>) -> Self {
        self.size[0] = width.into();
        self
    }

    pub fn high(mut self, height: impl Into<Length>) -> Self {
        self.size[1] = height.into();
        self
    }
}
