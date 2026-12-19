use super::CellSize;

/// Texels per true pixel at mip level 0.
pub const OVERSAMPLE: u32 = 4;

/// Where the cell sits inside a tile. A tile is the cell plus a margin of a quarter
/// cell, rounded up to whole pixels so every mip level stays exact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileLayout {
    cell_pixels: [u32; 2],
    margin_pixels: [u32; 2],
}

impl TileLayout {
    pub fn new(size: CellSize) -> Self {
        let cell_pixels = size.pixels();
        let margin_pixels = cell_pixels.map(|pixels| pixels.div_ceil(4));
        Self {
            cell_pixels,
            margin_pixels,
        }
    }

    pub fn cell_pixels(&self) -> [u32; 2] {
        self.cell_pixels
    }

    pub fn cell_texels(&self) -> [u32; 2] {
        self.cell_pixels.map(|pixels| pixels * OVERSAMPLE)
    }

    pub fn margin_texels(&self) -> [u32; 2] {
        self.margin_pixels.map(|pixels| pixels * OVERSAMPLE)
    }

    pub fn tile_texels(&self) -> [u32; 2] {
        let [cell_x, cell_y] = self.cell_texels();
        let [margin_x, margin_y] = self.margin_texels();
        [cell_x + 2 * margin_x, cell_y + 2 * margin_y]
    }
}
