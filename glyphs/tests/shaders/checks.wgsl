// Squares of two characters, to see whether glyphs stay put.

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    let square = vec2i(floor(surface.uv / settings.side));
    let is_dark = ((square.x + square.y) & 1) == 1;
    return lit(select('#', '.', is_dark), surface);
}
