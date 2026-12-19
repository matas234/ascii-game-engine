fn glyph(surface: Surface, settings: Settings) -> Glyph {
    let scale = fract(surface.uv / settings.size) * 2.0 - 1.0;
    if length(scale) > 1.0 {
        return lit(select(')', '(', scale.x < 0.0), surface);
    }
    var result = shaded(" .:-co8@", surface);
    result.colour *= settings.glow;
    return result;
}
