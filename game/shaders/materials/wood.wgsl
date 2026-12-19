// Planks with grain along the surface's u.

fn paint(pixel: Pixel, settings: Settings) -> Pixel {
    var out = pixel;
    let plank = floor(pixel.uv.y / settings.plank);
    let streak = noise(vec2f(pixel.uv.x * 1.5, pixel.uv.y * 30.0) + plank * 7.0);
    out.colour *= mix(0.6, 1.25, streak) * mix(0.8, 1.1, random_at(vec2i(i32(plank))));
    return out;
}

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    let planks = fract(surface.uv.y / settings.plank + 0.5) - 0.5;
    let from_gap = planks * settings.plank;
    let right = surface.uv_right.y;
    let down = surface.uv_down.y;
    if is_on_line(from_gap, right, down) {
        return lit(line_character(from_gap, right, down, surface), surface);
    }
    return shaded(" .-=~=+H#", surface);
}
