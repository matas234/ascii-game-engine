//! Writes each cell size's level 2 image and a sample sheet as upscaled PNGs.
//! Usage: cargo run -p glyphs --example glyph_pngs -- <output directory>

use std::path::Path;

use glyphs::glyph::{BUNDLED_FONT, CellSize, GlyphAtlas, SizeImage, ramp_by_ink};
use image::GrayImage;

const SAMPLE_LINES: &[&str] = &[
    "The quick brown fox jumps over 13 lazy dogs.",
    "0123456789 #%8&@|/\\-_= ()[]{}<> .:,;'\"`~^*+!?",
    "AaBbCcDdEeFfGgHhIiJjKkLlMmNnOoPpQqRrSsTtUuVvWwXxYyZz",
    "┌──┬──┐ ┏━━┳━━┓ ╔══╦══╗ █▀▄▌▐ ░▒▓ ▖▗▘▙▚▛▜▝▞▟",
    "│  │  │ ┃  ┃  ┃ ║  ║  ║ ←↑→↓ ·•°≈∙†‡○●◆",
    "├──┼──┤ ┣━━╋━━┫ ╠══╬══╣ ÀÉÎÕÜ ñç ß ½ ± ≤≥ √",
    "└──┴──┘ ┗━━┻━━┛ ╚══╩══╝",
];

fn size_name(size: CellSize) -> &'static str {
    match size {
        CellSize::Tiny => "tiny",
        CellSize::Small => "small",
        CellSize::Regular => "regular",
        CellSize::Large => "large",
    }
}

fn save_upscaled(texels: &[u8], width: u32, height: u32, scale: u32, path: &Path) {
    let image =
        GrayImage::from_raw(width, height, texels.to_vec()).expect("size matches");
    let filter = image::imageops::FilterType::Nearest;
    let big = image::imageops::resize(&image, width * scale, height * scale, filter);
    big.save(path).expect("PNG is written");
}

fn level_two_size(image: &SizeImage) -> [u32; 2] {
    [image.width() / 4, image.height() / 4]
}

fn composite_text(atlas: &GlyphAtlas, size: CellSize) -> (Vec<u8>, u32, u32) {
    let image = atlas.image(size);
    let [cell_w, cell_h] = size.pixels();
    let [tile_w, tile_h] = image.tile_texels().map(|texels| texels / 4);
    let [margin_x, margin_y] = image.margin_texels().map(|texels| texels / 4);
    let [atlas_w, _] = level_two_size(image);
    let level = image.level(2).expect("level 2 exists");
    let columns = SAMPLE_LINES
        .iter()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(1) as u32;
    let width = columns * cell_w + 2 * margin_x;
    let height = SAMPLE_LINES.len() as u32 * cell_h + 2 * margin_y;
    let mut canvas = vec![0u8; (width * height) as usize];
    for (row, line) in SAMPLE_LINES.iter().enumerate() {
        for (column, character) in line.chars().enumerate() {
            let Some(index) = atlas.characters().index_of(character) else {
                continue;
            };
            let tile_x = (index % image.tiles_per_row()) * tile_w;
            let tile_y = (index / image.tiles_per_row()) * tile_h;
            for y in 0..tile_h {
                for x in 0..tile_w {
                    let source = ((tile_y + y) * atlas_w + tile_x + x) as usize;
                    let target_x = column as u32 * cell_w + x;
                    let target_y = row as u32 * cell_h + y;
                    let slot = (target_y * width + target_x) as usize;
                    canvas[slot] = canvas[slot].max(level[source]);
                }
            }
        }
    }
    (canvas, width, height)
}

fn main() {
    let directory = std::env::args().nth(1).expect("an output directory");
    let directory = Path::new(&directory);
    std::fs::create_dir_all(directory).expect("directory exists");
    let atlas = GlyphAtlas::build(BUNDLED_FONT).expect("the bundled font builds");
    for size in CellSize::ALL {
        let name = size_name(size);
        let image = atlas.image(size);
        let [width, height] = level_two_size(image);
        let level = image.level(2).expect("level 2 exists");
        save_upscaled(
            level,
            width,
            height,
            2,
            &directory.join(format!("{name}_atlas.png")),
        );
        let (canvas, width, height) = composite_text(&atlas, size);
        save_upscaled(
            &canvas,
            width,
            height,
            8,
            &directory.join(format!("{name}_text.png")),
        );
    }
    println!("{}", ramp_by_ink(" .:-=+*#%@8&|/\\_"));
}
