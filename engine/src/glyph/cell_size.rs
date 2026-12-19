/// How big a material's characters are on screen, in pixels. They shrink once the
/// camera zooms out past `Camera::full_size_zoom`.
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

    /// The size nearest to this one scaled down. There are only these few because a
    /// glyph is crisp, and holds still, only on whole pixels.
    pub(crate) fn shrunk(self, scale: f32) -> Self {
        let height = |size: Self| size.pixels()[1] as f32;
        let wanted = height(self) * scale;
        let away = |size: &Self| (height(*size) - wanted).abs();
        Self::ALL
            .into_iter()
            .min_by(|a, b| away(a).total_cmp(&away(b)))
            .unwrap_or(self)
    }

    pub const fn index(self) -> usize {
        self as usize
    }
}
