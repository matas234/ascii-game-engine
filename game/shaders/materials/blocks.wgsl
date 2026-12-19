// Stone laid in rows, each row shifted by half a block: floors and walls.

struct Block {
    // Metres to the nearest joint beside and above or below.
    to_side: f32,
    to_row: f32,
    seed: f32,
}

fn block_at(uv: vec2f, size: vec2f) -> Block {
    let row = floor(uv.y / size.y);
    let shifted = uv.x + size.x * 0.5 * (row - 2.0 * floor(row / 2.0));
    let column = floor(shifted / size.x);
    let from_side = shifted - column * size.x;
    let from_row = uv.y - row * size.y;
    return Block(
        select(from_side, from_side - size.x, from_side > size.x / 2.0),
        select(from_row, from_row - size.y, from_row > size.y / 2.0),
        random_at(vec2i(vec2f(column, row))),
    );
}

fn paint(pixel: Pixel, settings: Settings) -> Pixel {
    var out = pixel;
    let block = block_at(pixel.uv, settings.block);
    let stain = cloudy_noise(pixel.uv * 0.6);
    out.colour *= settings.brightness * mix(0.75, 1.2, block.seed) * mix(0.7, 1.15, stain);
    return out;
}

fn joint_glyph(surface: Surface, away: f32, right: f32, down: f32) -> Glyph {
    var joint = lit(line_character(away, right, down, surface), surface);
    joint.colour *= 0.5;
    return joint;
}

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    let block = block_at(surface.uv, settings.block);
    if is_on_line(block.to_row, surface.uv_right.y, surface.uv_down.y) {
        return joint_glyph(surface, block.to_row, surface.uv_right.y, surface.uv_down.y);
    }
    if is_on_line(block.to_side, surface.uv_right.x, surface.uv_down.x) {
        return joint_glyph(surface, block.to_side, surface.uv_right.x, surface.uv_down.x);
    }
    var face = surface;
    face.light *= mix(0.45, 1.7, surface.seed * 0.35 + block.seed * 0.65);
    return shaded(" .,:;=+xo%8#", face);
}
