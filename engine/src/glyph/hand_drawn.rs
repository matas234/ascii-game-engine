use std::ops::Range;

use super::CellSize;
use super::tile::Tile;
use super::tile_layout::TileLayout;

#[derive(Clone, Copy)]
enum Weight {
    Light,
    Heavy,
    Double,
}

/// Box drawing characters with one weight, and which arms they have: u, d, l, r.
const LINES: &[(char, Weight, &str)] = &[
    ('─', Weight::Light, "lr"),
    ('│', Weight::Light, "ud"),
    ('┌', Weight::Light, "dr"),
    ('┐', Weight::Light, "dl"),
    ('└', Weight::Light, "ur"),
    ('┘', Weight::Light, "ul"),
    ('├', Weight::Light, "udr"),
    ('┤', Weight::Light, "udl"),
    ('┬', Weight::Light, "dlr"),
    ('┴', Weight::Light, "ulr"),
    ('┼', Weight::Light, "udlr"),
    ('━', Weight::Heavy, "lr"),
    ('┃', Weight::Heavy, "ud"),
    ('┏', Weight::Heavy, "dr"),
    ('┓', Weight::Heavy, "dl"),
    ('┗', Weight::Heavy, "ur"),
    ('┛', Weight::Heavy, "ul"),
    ('┣', Weight::Heavy, "udr"),
    ('┫', Weight::Heavy, "udl"),
    ('┳', Weight::Heavy, "dlr"),
    ('┻', Weight::Heavy, "ulr"),
    ('╋', Weight::Heavy, "udlr"),
    ('═', Weight::Double, "lr"),
    ('║', Weight::Double, "ud"),
    ('╔', Weight::Double, "dr"),
    ('╗', Weight::Double, "dl"),
    ('╚', Weight::Double, "ur"),
    ('╝', Weight::Double, "ul"),
    ('╠', Weight::Double, "udr"),
    ('╣', Weight::Double, "udl"),
    ('╦', Weight::Double, "dlr"),
    ('╩', Weight::Double, "ulr"),
    ('╬', Weight::Double, "udlr"),
];

/// Rectangles in eighths of the cell: left, top, right, bottom.
type Eighths = [u32; 4];

const UPPER_HALF: Eighths = [0, 0, 8, 4];
const RIGHT_HALF: Eighths = [4, 0, 8, 8];
const UPPER_LEFT: Eighths = [0, 0, 4, 4];
const UPPER_RIGHT: Eighths = [4, 0, 8, 4];
const LOWER_LEFT: Eighths = [0, 4, 4, 8];
const LOWER_RIGHT: Eighths = [4, 4, 8, 8];

fn lower_eighths(count: u32) -> Eighths {
    [0, 8 - count, 8, 8]
}

fn left_eighths(count: u32) -> Eighths {
    [0, 0, count, 8]
}

fn block_rectangles(character: char) -> Option<Vec<Eighths>> {
    let rectangles = match character {
        '▀' => vec![UPPER_HALF],
        '▁'..='█' => vec![lower_eighths(character as u32 - 0x2580)],
        '▉'..='▏' => vec![left_eighths(0x2590 - character as u32)],
        '▐' => vec![RIGHT_HALF],
        '▔' => vec![[0, 0, 8, 1]],
        '▕' => vec![[7, 0, 8, 8]],
        '▖' => vec![LOWER_LEFT],
        '▗' => vec![LOWER_RIGHT],
        '▘' => vec![UPPER_LEFT],
        '▙' => vec![UPPER_LEFT, LOWER_LEFT, LOWER_RIGHT],
        '▚' => vec![UPPER_LEFT, LOWER_RIGHT],
        '▛' => vec![UPPER_LEFT, UPPER_RIGHT, LOWER_LEFT],
        '▜' => vec![UPPER_LEFT, UPPER_RIGHT, LOWER_RIGHT],
        '▝' => vec![UPPER_RIGHT],
        '▞' => vec![UPPER_RIGHT, LOWER_LEFT],
        '▟' => vec![UPPER_RIGHT, LOWER_LEFT, LOWER_RIGHT],
        _ => return None,
    };
    Some(rectangles)
}

/// A cell's worth of ink drawn on the pixel grid, so neighbours join exactly.
/// `None` for characters that come from the font.
pub fn draw(character: char, size: CellSize) -> Option<Tile> {
    let layout = TileLayout::new(size);
    let mut tile = Tile::blank(layout);
    if let Some(rectangles) = block_rectangles(character) {
        rectangles
            .iter()
            .for_each(|rectangle| fill_eighths(&mut tile, *rectangle));
        return Some(tile);
    }
    if let Some(keep) = shade_rule(character) {
        fill_shade(&mut tile, keep);
        return Some(tile);
    }
    let (_, weight, arms) = LINES.iter().find(|(c, ..)| *c == character)?;
    draw_lines(&mut tile, *weight, arms, size);
    Some(tile)
}

fn fill_eighths(tile: &mut Tile, [left, top, right, bottom]: Eighths) {
    let [width, height] = tile.layout().cell_pixels();
    let scale = |eighths: u32, pixels: u32| (eighths * pixels + 4) / 8;
    // A thin bar never rounds away to nothing.
    let end = |from: u32, eighths: u32, pixels: u32| {
        scale(eighths, pixels).max(scale(from, pixels) + 1)
    };
    let from = [scale(left, width), scale(top, height)];
    let to = [end(left, right, width), end(top, bottom, height)];
    tile.fill_cell_pixels(from, to);
}

fn shade_rule(character: char) -> Option<fn(u32, u32) -> bool> {
    match character {
        '░' => Some(|x, y| x % 2 == 0 && y % 2 == 0),
        '▒' => Some(|x, y| (x + y) % 2 == 0),
        '▓' => Some(|x, y| x % 2 == 0 || y % 2 == 0),
        _ => None,
    }
}

fn fill_shade(tile: &mut Tile, keep: fn(u32, u32) -> bool) {
    let [width, height] = tile.layout().cell_pixels();
    (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .filter(|(x, y)| keep(*x, *y))
        .for_each(|(x, y)| tile.fill_cell_pixel(x, y));
}

fn light_thickness(size: CellSize) -> u32 {
    match size {
        CellSize::Large => 2,
        _ => 1,
    }
}

/// The pixel ranges the parallel lines of one weight cover along an axis.
fn bands(weight: Weight, thickness: u32, length: u32) -> Vec<Range<u32>> {
    let centre = length / 2;
    match weight {
        Weight::Light => {
            std::iter::once((length - thickness) / 2..(length + thickness) / 2)
                .collect()
        }
        Weight::Heavy => {
            std::iter::once(centre - thickness..centre + thickness).collect()
        }
        Weight::Double => vec![
            centre - 1 - thickness..centre - 1,
            centre..centre + thickness,
        ],
    }
}

#[derive(Clone, Copy)]
struct AxisArms {
    before: bool,
    after: bool,
    perpendicular_before: bool,
    perpendicular_after: bool,
}

fn band(bands: &[Range<u32>], index: usize) -> &Range<u32> {
    &bands[index.min(bands.len() - 1)]
}

/// Where line `k` of an axis starts, where it ends, and the gap a perpendicular arm
/// cuts into it. Two lines of a double junction meet their own neighbours, not each
/// other, which is what the index arithmetic below picks out.
fn line_segments(
    arms: AxisArms,
    k: usize,
    perpendicular: &[Range<u32>],
    length: u32,
) -> Vec<Range<u32>> {
    let start = if arms.before {
        0
    } else {
        match (arms.perpendicular_before, arms.perpendicular_after) {
            (false, false) => length / 2,
            (false, true) => band(perpendicular, k).start,
            (true, false) => band(perpendicular, 1 - k).start,
            (true, true) => band(perpendicular, 1).start,
        }
    };
    let end = if arms.after {
        length
    } else {
        match (arms.perpendicular_before, arms.perpendicular_after) {
            (false, false) => length / 2,
            (false, true) => band(perpendicular, 1 - k).end,
            (true, false) => band(perpendicular, k).end,
            (true, true) => band(perpendicular, 0).end,
        }
    };
    let full = start..end;
    let toward_perpendicular = if k == 0 {
        arms.perpendicular_before
    } else {
        arms.perpendicular_after
    };
    let is_double = perpendicular.len() == 2;
    if !(arms.before && arms.after && toward_perpendicular && is_double) {
        return vec![full];
    }
    let gap = perpendicular[0].start..perpendicular[1].end;
    vec![full.start..gap.start, gap.end..full.end]
}

fn draw_lines(tile: &mut Tile, weight: Weight, arms: &str, size: CellSize) {
    let [width, height] = tile.layout().cell_pixels();
    let thickness = light_thickness(size);
    let rows = bands(weight, thickness, height);
    let columns = bands(weight, thickness, width);
    let has = |arm: char| arms.contains(arm);
    let horizontal = AxisArms {
        before: has('l'),
        after: has('r'),
        perpendicular_before: has('u'),
        perpendicular_after: has('d'),
    };
    let vertical = AxisArms {
        before: has('u'),
        after: has('d'),
        perpendicular_before: has('l'),
        perpendicular_after: has('r'),
    };
    for (k, row) in rows.iter().enumerate() {
        for run in line_segments(horizontal, k, &columns, width) {
            tile.fill_cell_pixels([run.start, row.start], [run.end, row.end]);
        }
    }
    for (k, column) in columns.iter().enumerate() {
        for run in line_segments(vertical, k, &rows, height) {
            tile.fill_cell_pixels([column.start, run.start], [column.end, run.end]);
        }
    }
}
