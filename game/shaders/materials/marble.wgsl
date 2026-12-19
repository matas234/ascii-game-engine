// Pale stone with dark veins.

fn vein_at(uv: vec2f) -> f32 {
    let bend = cloudy_noise(uv * 1.3) * 3.0;
    let wave = abs(sin((uv.x + uv.y * 0.6 + bend) * 2.4));
    return 1.0 - smoothstep(0.0, 0.16, wave);
}

fn paint(pixel: Pixel, settings: Settings) -> Pixel {
    var out = pixel;
    out.colour *= mix(1.0, 0.45, vein_at(pixel.uv) * settings.veins);
    return out;
}

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    if vein_at(surface.uv) * settings.veins > 0.55 {
        return lit(select('/', '~', surface.seed > 0.6), surface);
    }
    return shaded(" .:-=+oO0%@", surface);
}
