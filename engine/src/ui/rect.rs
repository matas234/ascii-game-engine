use glam::{IVec2, Vec2};

/// A rectangle of cells or pixels. `high` is just outside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Rect {
    pub low: IVec2,
    pub high: IVec2,
}

impl Rect {
    pub fn at(low: IVec2, size: IVec2) -> Self {
        Self {
            low,
            high: low + size,
        }
    }

    pub fn size(&self) -> IVec2 {
        self.high - self.low
    }

    pub fn is_empty(&self) -> bool {
        self.size().min_element() <= 0
    }

    pub fn shifted(&self, by: IVec2) -> Self {
        Self::at(self.low + by, self.size())
    }

    pub fn overlap(&self, other: &Self) -> Self {
        Self {
            low: self.low.max(other.low),
            high: self.high.min(other.high),
        }
    }

    pub fn contains(&self, at: IVec2) -> bool {
        at.cmpge(self.low).all() && at.cmplt(self.high).all()
    }

    pub fn is_under(&self, cursor: Vec2) -> bool {
        self.contains(cursor.floor().as_ivec2())
    }

    /// The pixels of a rectangle of cells, on a grid that starts at `corner`.
    pub fn in_pixels(&self, corner: IVec2, cell: IVec2) -> Self {
        Self {
            low: corner + self.low * cell,
            high: corner + self.high * cell,
        }
    }
}
