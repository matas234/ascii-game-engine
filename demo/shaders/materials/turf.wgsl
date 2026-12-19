// Ground under the grass: islands of moss in letters that keep to the grid, and a few
// crumbs between them. The blades that stand on it are a swarm.

fn paint(pixel: Pixel, settings: Settings) -> Pixel {
    var out = pixel;
    let patches = cloudy_noise(pixel.position.xy * 0.45);
    out.colour = mix(pixel.colour, settings.dry, smoothstep(0.45, 0.8, patches) * 0.6);
    return out;
}

// 0 outside an island, 1 well inside.
fn moss(ground: vec2f, settings: Settings) -> f32 {
    let height = noise(ground * 0.3 + 5.0) * 0.75 + noise(ground * 1.7) * 0.25;
    return smoothstep(1.0 - settings.spread, 1.15 - settings.spread, height);
}

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    let covered = moss(surface.position.xy, settings);
    if surface.seed < covered * 0.85 {
        let letter = pick("_cad8d0Q8B0Q", covered * 0.6 + surface.other_seed * 0.4);
        let shade = mix(0.4, 1.0, surface.other_seed);
        return glyph_of(letter, settings.moss * surface.light * shade);
    }
    if surface.other_seed > settings.crumbs {
        return no_glyph();
    }
    return glyph_of(pick(".,'`", surface.seed), surface.colour * surface.light);
}
