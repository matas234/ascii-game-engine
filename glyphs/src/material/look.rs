use crate::glyph::CellSize;

/// How a material's glyphs are laid out, whatever characters they show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub size: CellSize,
    pub layout: Layout,
    pub outline: Outline,
    /// Shows the world reflected. The surface must be flat.
    pub mirror: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    /// Upright rows and columns, like text in a terminal.
    #[default]
    Grid,
    /// A lattice along the surface's uv. Glyphs ride on the surface as it bends.
    Surface,
    /// No glyphs of its own. It still hides what is behind it and casts shadows,
    /// so it suits ground that a swarm covers.
    Bare,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outline {
    #[default]
    None,
    /// Where the object ends and something further away begins.
    Silhouette,
    /// The silhouette and every sharp fold.
    Creases,
}

impl Look {
    pub const fn new(size: CellSize) -> Self {
        Self {
            size,
            layout: Layout::Grid,
            outline: Outline::None,
            mirror: false,
        }
    }

    pub const fn on_surface(self) -> Self {
        Self {
            layout: Layout::Surface,
            ..self
        }
    }

    pub const fn bare(self) -> Self {
        Self {
            layout: Layout::Bare,
            ..self
        }
    }

    pub const fn mirror(self) -> Self {
        Self {
            mirror: true,
            ..self
        }
    }

    pub const fn outlined(self, outline: Outline) -> Self {
        Self { outline, ..self }
    }
}
