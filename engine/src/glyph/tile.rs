use super::tile_layout::{OVERSAMPLE, TileLayout};

/// One character's coverage at mip level 0, margin included.
#[derive(Clone)]
pub struct Tile {
    layout: TileLayout,
    width: usize,
    texels: Vec<u8>,
}

impl Tile {
    pub fn blank(layout: TileLayout) -> Self {
        let [width, height] = layout.tile_texels().map(|texels| texels as usize);
        Self {
            layout,
            width,
            texels: vec![0; width * height],
        }
    }

    pub fn layout(&self) -> TileLayout {
        self.layout
    }

    pub fn rows(&self) -> impl Iterator<Item = &[u8]> {
        self.texels.chunks_exact(self.width)
    }

    pub fn height(&self) -> usize {
        self.texels.len() / self.width
    }

    /// The smallest box of whole pixels around the ink: left, top, right and bottom,
    /// from the cell's top left corner. Ink in the margin is outside the cell.
    pub fn ink_box(&self) -> [i32; 4] {
        let inked = self.rows().zip(0..).flat_map(|(texels, row)| {
            let columns = texels.iter().zip(0..).filter(|(texel, _)| **texel > 0);
            columns.map(move |(_, column)| [column, row])
        });
        let [left_margin, top_margin] = self.layout.margin_texels();
        let pixel = |texel: u32, margin: u32| {
            (texel / OVERSAMPLE) as i32 - (margin / OVERSAMPLE) as i32
        };
        inked
            .map(|[x, y]| [pixel(x, left_margin), pixel(y, top_margin)])
            .map(|[x, y]| [x, y, x + 1, y + 1])
            .reduce(|a, b| {
                let [left, top] = [a[0].min(b[0]), a[1].min(b[1])];
                [left, top, a[2].max(b[2]), a[3].max(b[3])]
            })
            .unwrap_or_default()
    }

    /// Raises the texel to `coverage`. Coordinates outside the tile are ignored.
    pub fn raise(&mut self, x: i64, y: i64, coverage: u8) {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            return;
        };
        if x >= self.width || y >= self.height() {
            return;
        }
        let texel = &mut self.texels[y * self.width + x];
        *texel = (*texel).max(coverage);
    }

    /// Fills a rectangle given in whole pixels from the cell's top left corner.
    pub fn fill_cell_pixels(&mut self, from: [u32; 2], to: [u32; 2]) {
        for y in from[1]..to[1] {
            for x in from[0]..to[0] {
                self.fill_cell_pixel(x, y);
            }
        }
    }

    pub fn fill_cell_pixel(&mut self, x: u32, y: u32) {
        let [margin_x, margin_y] = self.layout.margin_texels();
        let left = i64::from(margin_x + x * OVERSAMPLE);
        let top = i64::from(margin_y + y * OVERSAMPLE);
        for row in 0..i64::from(OVERSAMPLE) {
            for column in 0..i64::from(OVERSAMPLE) {
                self.raise(left + column, top + row, 255);
            }
        }
    }

    pub fn mean_cell_coverage(&self) -> f32 {
        let [margin_x, margin_y] = self.layout.margin_texels().map(|t| t as usize);
        let [cell_x, cell_y] = self.layout.cell_texels().map(|t| t as usize);
        let sum: u64 = self
            .rows()
            .skip(margin_y)
            .take(cell_y)
            .flat_map(|row| row[margin_x..margin_x + cell_x].iter())
            .map(|texel| u64::from(*texel))
            .sum();
        sum as f32 / (255.0 * (cell_x * cell_y) as f32)
    }
}

impl Tile {
    /// Every texel becomes the strongest one within `radius` texels, which
    /// thickens strokes by `2 * radius` texels.
    pub fn dilated(&self, radius: u32) -> Tile {
        if radius == 0 {
            return self.clone();
        }
        let radius = radius as i64;
        let mut result = Tile::blank(self.layout);
        for (y, row) in self.rows().enumerate() {
            for (x, coverage) in row.iter().enumerate().filter(|(_, c)| **c > 0) {
                result.raise_square(x as i64, y as i64, radius, *coverage);
            }
        }
        result
    }

    fn raise_square(&mut self, x: i64, y: i64, radius: i64, coverage: u8) {
        for row in y - radius..=y + radius {
            for column in x - radius..=x + radius {
                self.raise(column, row, coverage);
            }
        }
    }

    /// How far the pixels are from fully covered or empty, summed. Low means that
    /// strokes land on whole pixels at the true size.
    pub fn blur(&self) -> u64 {
        let block = OVERSAMPLE as usize;
        let full = 255 * (block * block) as u64;
        self.texels
            .chunks_exact(self.width * block)
            .flat_map(|rows| (0..self.width / block).map(move |x| (rows, x)))
            .map(|(rows, x)| {
                let sum: u64 = (0..block)
                    .flat_map(|row| &rows[row * self.width + x * block..][..block])
                    .map(|texel| u64::from(*texel))
                    .sum();
                sum * (full - sum)
            })
            .sum()
    }
}

impl Tile {
    /// Every texel is either fully covered or empty.
    pub fn binarized(&self, threshold: u8) -> Tile {
        let mut result = self.clone();
        result
            .texels
            .iter_mut()
            .for_each(|texel| *texel = if *texel >= threshold { 255 } else { 0 });
        result
    }

    /// Keeps only texels whose whole `radius` neighbourhood is covered, which
    /// thins strokes by `2 * radius` texels. Expects a binarized tile.
    pub fn eroded(&self, radius: u32) -> Tile {
        let radius = radius as i64;
        let mut result = Tile::blank(self.layout);
        for y in 0..self.height() as i64 {
            for x in 0..self.width as i64 {
                if self.window_covered(x, y, radius) {
                    result.raise(x, y, 255);
                }
            }
        }
        result
    }

    fn window_covered(&self, x: i64, y: i64, radius: i64) -> bool {
        (y - radius..=y + radius)
            .flat_map(|row| (x - radius..=x + radius).map(move |column| (column, row)))
            .all(|(column, row)| self.coverage_at(column, row) > 0)
    }

    fn coverage_at(&self, x: i64, y: i64) -> u8 {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            return 0;
        };
        if x >= self.width || y >= self.height() {
            return 0;
        }
        self.texels[y * self.width + x]
    }
}
