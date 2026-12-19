// Shape and light only, for small things such as leather, horn and iron.

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    var plain = surface;
    let halfway = normalize(-frame.forward - frame.sun_direction);
    let shine = pow(saturate(dot(surface.normal, halfway)), 24.0) * settings.shine;
    plain.light += shine * frame.sun_colour;
    var result = shaded(" .:-=+*#%@", plain);
    result.glow = settings.glow;
    result.colour += surface.colour * settings.glow;
    return result;
}
