use fontdue::{Font, FontSettings};

use super::font_glyphs::FontFit;
use super::tile::Tile;
use super::tile_layout::TileLayout;
use super::{CellSize, CharacterSet, hand_drawn};

pub const BUNDLED_FONT: &[u8] =
    include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");

#[derive(Debug, thiserror::Error)]
pub enum FontError {
    #[error("the font could not be read: {0}")]
    Unreadable(String),
    #[error("the font has no glyph for {0:?}")]
    MissingCharacter(char),
}

pub const MIP_LEVELS: usize = 3;
const TILES_PER_ROW: u32 = 32;

/// The glyph images of every cell size.
pub struct GlyphAtlas {
    characters: CharacterSet,
    images: Vec<SizeImage>,
}

/// One cell size's image: a grid of equal tiles, one coverage byte per texel.
/// Level 0 is 4 texels per pixel, level 1 is 2 and level 2 is the true pixel size.
pub struct SizeImage {
    layout: TileLayout,
    width: u32,
    height: u32,
    levels: [Vec<u8>; MIP_LEVELS],
    ink: Vec<f32>,
    ink_boxes: Vec<[i32; 4]>,
}

impl GlyphAtlas {
    pub fn build(font: &[u8]) -> Result<Self, FontError> {
        let font = Font::from_bytes(font, FontSettings::default())
            .map_err(|message| FontError::Unreadable(message.to_string()))?;
        let characters = CharacterSet::new();
        let images = CellSize::ALL
            .iter()
            .map(|size| SizeImage::build(&font, &characters, *size))
            .collect::<Result<_, _>>()?;
        Ok(Self { characters, images })
    }

    pub fn characters(&self) -> &CharacterSet {
        &self.characters
    }

    pub fn image(&self, size: CellSize) -> &SizeImage {
        &self.images[size.index()]
    }
}

impl SizeImage {
    fn build(
        font: &Font,
        characters: &CharacterSet,
        size: CellSize,
    ) -> Result<Self, FontError> {
        let layout = TileLayout::new(size);
        let fit = FontFit::new(font, layout)?;
        let tiles = characters
            .characters()
            .iter()
            .map(|character| draw_tile(font, &fit, *character, size))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self::assemble(layout, &tiles))
    }

    fn assemble(layout: TileLayout, tiles: &[Tile]) -> Self {
        let [tile_width, tile_height] = layout.tile_texels();
        let rows = (tiles.len() as u32).div_ceil(TILES_PER_ROW).max(1);
        let width = TILES_PER_ROW * tile_width;
        let height = rows * tile_height;
        let mut base = vec![0; width as usize * height as usize];
        for (index, tile) in tiles.iter().enumerate() {
            let column = index as u32 % TILES_PER_ROW;
            let row = index as u32 / TILES_PER_ROW;
            copy_tile(
                &mut base,
                width as usize,
                tile,
                [column * tile_width, row * tile_height],
            );
        }
        let middle = halve(&base, width as usize);
        let coarse = halve(&middle, width as usize / 2);
        Self {
            layout,
            width,
            height,
            levels: [base, middle, coarse],
            ink: tiles.iter().map(Tile::mean_cell_coverage).collect(),
            ink_boxes: tiles.iter().map(Tile::ink_box).collect(),
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// Bytes of mip `level`, whose size is the base size divided by 2^level.
    pub fn level(&self, level: usize) -> Option<&[u8]> {
        self.levels.get(level).map(Vec::as_slice)
    }

    pub fn tiles_per_row(&self) -> u32 {
        TILES_PER_ROW
    }

    /// Size of a tile in level 0 texels.
    pub fn tile_texels(&self) -> [u32; 2] {
        self.layout.tile_texels()
    }

    /// Size of the cell in level 0 texels.
    pub fn cell_texels(&self) -> [u32; 2] {
        self.layout.cell_texels()
    }

    /// The offset of the cell inside its tile, in level 0 texels.
    pub fn margin_texels(&self) -> [u32; 2] {
        self.layout.margin_texels()
    }

    /// The box of whole pixels around each character's ink: left, top, right and
    /// bottom, from the cell's top left corner.
    pub fn ink_boxes(&self) -> &[[i32; 4]] {
        &self.ink_boxes
    }

    /// The mean coverage of the cell, from 0 to 1.
    pub fn ink(&self, index: u32) -> Option<f32> {
        self.ink.get(index as usize).copied()
    }
}

fn draw_tile(
    font: &Font,
    fit: &FontFit,
    character: char,
    size: CellSize,
) -> Result<Tile, FontError> {
    if let Some(tile) = hand_drawn::draw(character, size) {
        return Ok(tile);
    }
    if font.lookup_glyph_index(character) == 0 {
        return Err(FontError::MissingCharacter(character));
    }
    Ok(fit.rasterize(font, character))
}

fn copy_tile(image: &mut [u8], image_width: usize, tile: &Tile, origin: [u32; 2]) {
    for (row, texels) in tile.rows().enumerate() {
        let start = (origin[1] as usize + row) * image_width + origin[0] as usize;
        image[start..start + texels.len()].copy_from_slice(texels);
    }
}

/// Exact 2x2 box average, rounded to nearest.
fn halve(source: &[u8], width: usize) -> Vec<u8> {
    source
        .chunks_exact(width * 2)
        .flat_map(|rows| {
            let (top, bottom) = rows.split_at(width);
            (0..width / 2).map(move |x| {
                let sum: u16 =
                    [top[2 * x], top[2 * x + 1], bottom[2 * x], bottom[2 * x + 1]]
                        .iter()
                        .map(|texel| u16::from(*texel))
                        .sum();
                ((sum + 2) / 4) as u8
            })
        })
        .collect()
}
