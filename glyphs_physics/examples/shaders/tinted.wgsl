fn glyph(surface: Surface, settings: Settings) -> Glyph {
    var result = shaded(" .:-=+*#%@", surface);
    result.colour *= settings.tint;
    return result;
}
