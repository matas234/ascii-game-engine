// The glass itself shows only a few slanted glints over the image in it.

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    let band = fract((surface.uv.x + surface.uv.y) * settings.glints);
    if band > 0.06 {
        return no_glyph();
    }
    return glyph_of('/', surface.colour * (surface.light * 0.3 + 0.03));
}
