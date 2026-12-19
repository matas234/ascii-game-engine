// The model's own colour, as denser characters where more light falls.

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    return shaded(" .:-=+*#%@", surface);
}
