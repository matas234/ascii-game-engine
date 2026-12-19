// Loose ground: mostly dots with a pebble here and there.

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    var ground = surface;
    let worn = mix(0.4, 1.3, cloudy_noise(surface.uv * 1.1));
    ground.light *= worn * mix(0.6, 1.4, surface.seed);
    if surface.other_seed < settings.pebbles {
        return lit('o', ground);
    }
    return shaded(" .,.:'~;", ground);
}
