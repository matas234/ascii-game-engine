// Panes of coloured glass with the moon behind them.

fn pane_colour(uv: vec2f) -> vec3f {
    let pane = vec2i(floor(uv * vec2f(3.0, 2.0) + sin(uv.yx * 4.0) * 0.4));
    let hue = random_at(pane) * 6.2831853;
    return 0.5 + 0.5 * cos(vec3f(hue, hue + 2.1, hue + 4.2));
}

fn paint(pixel: Pixel, settings: Settings) -> Pixel {
    var out = pixel;
    out.colour = pane_colour(pixel.uv);
    return out;
}

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    let behind = settings.glow * mix(0.6, 1.0, surface.seed);
    let colour = surface.colour * (surface.light * 0.5 + behind);
    return glyph_of(pick("+*%#&8", surface.seed), colour);
}
