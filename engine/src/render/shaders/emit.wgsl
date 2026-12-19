@group(2) @binding(3) var<storage, read_write> placed_glyphs: array<PlacedGlyph>;

const GLOW_GAIN = 2.5;

fn emit(glyph: Glyph, position: vec2f, depth: f32, normal: vec3f, size: u32) {
    let brightness = max(max(glyph.colour.r, glyph.colour.g), glyph.colour.b);
    if glyph.character == 0u || brightness < 0.002 || glyph.scale <= 0.0 {
        return;
    }
    let index = atomicAdd(&tally.glyphs, 1u);
    if index >= frame.glyph_capacity {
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
