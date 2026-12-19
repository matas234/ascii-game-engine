// Short grass that stays on the grid. Wind shows as characters leaning over in waves.

fn paint(pixel: Pixel, settings: Settings) -> Pixel {
    var out = pixel;
    let patches = cloudy_noise(pixel.position.xy * 0.45);
    out.colour = mix(pixel.colour, settings.dry, smoothstep(0.45, 0.8, patches) * 0.6);
    return out;
}

// How far blades lean to the right on screen.
fn lean(surface: Surface, settings: Settings) -> f32 {
    let ground = surface.position.xy;
    let pushed = field(settings.trampling, ground).xy * 2.5 + wind_at(ground) * 0.8;
    return dot(vec3f(pushed, 0.0), frame.right) + (surface.seed - 0.5) * 0.7;
}

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    var blades = surface;
    let height = noise(surface.position.xy * 2.3) * 0.6 + surface.other_seed * 0.4;
    blades.light *= mix(0.25, 1.1, height);
    var result = shaded(" .,,:;", blades);
    if height < settings.bare {
        return result;
    }
    let leaning = lean(surface, settings);
    result.character = pick("\\\\'|\"|,//", leaning * 0.45 + 0.5);
    return result;
}
