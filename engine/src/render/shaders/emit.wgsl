@group(2) @binding(3) var<storage, read_write> placed_glyphs: array<PlacedGlyph>;

const GLOW_GAIN = 2.5;
const NO_PLACE = 0xffffffffu;

// Where the next glyph goes. Those of portraits come after all of the world's, because
// they are drawn later. Past the end when there is no room.
fn next_place() -> u32 {
    if !is_portrait {
        let index = atomicAdd(&tally.glyphs, 1u);
        return select(NO_PLACE, index, index < frame.glyph_capacity);
    }
    let index = atomicAdd(&tally.portrait_glyphs, 1u);
    return select(NO_PLACE, frame.glyph_capacity + index, index < PORTRAIT_CAPACITY);
}

fn emit(glyph: Glyph, position: vec2f, depth: f32, normal: vec3f, size: u32) {
    let brightness = max(max(glyph.colour.r, glyph.colour.g), glyph.colour.b);
    if glyph.character == 0u || brightness < 0.002 || glyph.scale <= 0.0 {
        return;
    }
    let index = next_place();
    if index == NO_PLACE {
        return;
    }
    placed_glyphs[index] = PlacedGlyph(
        position + glyph.offset,
        depth,
        pack_hdr(glyph.colour * (1.0 + glyph.glow * GLOW_GAIN)),
        pack_shape(glyph.character, size, glyph.turn, glyph.scale),
        pack2x16float(plane_slope(normal) * 1024.0),
    );
}
