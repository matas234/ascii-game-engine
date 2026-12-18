/// How big a material's characters are on screen. The size is in pixels and does
/// not change with distance or zoom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CellSize {
    /// Reads as texture more than as text, for heroes and faces.
    Tiny,
    /// For props and anything that needs a clear shape.
    Small,
    /// Floors, walls and most of the picture.
    #[default]
    Regular,
    Large,
}

impl CellSize {
    pub const ALL: [Self; 4] = [Self::Tiny, Self::Small, Self::Regular, Self::Large];

    /// Width and height of one cell. Both are even, so a cell has a middle pixel
    /// corner and its glyph lands on whole pixels.
    pub const fn pixels(self) -> [u32; 2] {
        match self {
            Self::Tiny => [4, 6],
            Self::Small => [6, 10],
            Self::Regular => [10, 16],
            Self::Large => [14, 24],
        }
    }

    pub const fn index(self) -> usize {
        self as usize
    }
}
