use glyphs::glyph::{BUNDLED_FONT, CellSize, GlyphAtlas, ramp_by_ink};

fn atlas() -> GlyphAtlas {
    GlyphAtlas::build(BUNDLED_FONT).expect("the bundled font builds")
}

#[test]
fn level_sizes_halve() {
    let atlas = atlas();
    for size in CellSize::ALL {
        let image = atlas.image(size);
        let base = (image.width() * image.height()) as usize;
        assert_eq!(image.level(0).map(<[u8]>::len), Some(base));
        assert_eq!(image.level(1).map(<[u8]>::len), Some(base / 4));
        assert_eq!(image.level(2).map(<[u8]>::len), Some(base / 16));
        assert!(image.level(3).is_none());
    }
}

#[test]
fn space_has_no_ink_and_blocks_have_exact_ink() {
    let atlas = atlas();
    let set = atlas.characters();
    let image = atlas.image(CellSize::Regular);
    let ink = |character: char| {
        let index = set.index_of(character).expect("in the set");
        image.ink(index).expect("has ink")
    };
    assert_eq!(ink(' '), 0.0);
    assert_eq!(ink('█'), 1.0);
    assert_eq!(ink('▀'), 0.5);
    assert_eq!(ink('▒'), 0.5);
    assert_eq!(ink('░'), 0.25);
}

#[test]
fn box_lines_reach_the_cell_edges() {
    let atlas = atlas();
    let index = atlas.characters().index_of('─').expect("in the set") as usize;
    let image = atlas.image(CellSize::Regular);
    let [tile_width, tile_height] = image.tile_texels();
    let [margin_x, margin_y] = image.margin_texels();
    let [cell_width, cell_height] = image.cell_texels();
    let base = image.level(0).expect("level 0");
    let column = (index % image.tiles_per_row() as usize) * tile_width as usize;
    let row = (index / image.tiles_per_row() as usize) * tile_height as usize;
    let covered = |x: u32, y: u32| {
        base[(row + y as usize) * image.width() as usize + column + x as usize] > 0
    };
    let middle = margin_y + cell_height / 2 - 1;
    assert!(covered(margin_x, middle));
    assert!(covered(margin_x + cell_width - 1, middle));
    assert!(!covered(margin_x - 1, middle));
}

#[test]
fn ramp_runs_from_light_to_heavy() {
    let ramp = ramp_by_ink("█.:#");
    assert_eq!(ramp.chars().next(), Some('.'));
    assert_eq!(ramp.chars().last(), Some('█'));
    assert_eq!(ramp_by_ink(" █").chars().next(), Some(' '));
}
