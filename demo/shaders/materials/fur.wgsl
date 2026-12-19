// Short strands. The texture carries the pattern, so the characters stay plain.

fn paint(pixel: Pixel, settings: Settings) -> Pixel {
    var out = pixel;
    out.colour *= settings.brightness;
    return out;
}

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    let shade = mix(0.75, 1.25, surface.seed);
    var strand = surface;
    strand.colour *= shade;
    return shaded(" .:;!il|H#", strand);
}
