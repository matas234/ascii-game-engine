// Overlapping scales that bend with the skin, with a dark rim around each.

struct Scale {
    // From the scale's middle, -1 to 1 across and along.
    at: vec2f,
    seed: f32,
}

fn scale_at(uv: vec2f, size: f32) -> Scale {
    let row = floor(uv.y / size);
    let shifted = uv.x / size + 0.5 * (row - 2.0 * floor(row / 2.0));
    let column = floor(shifted);
    let inside = vec2f(shifted - column, uv.y / size - row) * 2.0 - 1.0;
    return Scale(inside, random_at(vec2i(vec2f(column, row))));
}

fn paint(pixel: Pixel, settings: Settings) -> Pixel {
    var out = pixel;
    let scale = scale_at(pixel.uv, settings.size);
    let rim = smoothstep(0.55, 1.0, length(scale.at * vec2f(0.9, 0.8)));
    out.colour *= settings.brightness * mix(0.7, 1.3, scale.seed) * mix(1.0, 0.45, rim);
    return out;
}

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    let scale = scale_at(surface.uv, settings.size);
    var result = shaded(" .:-c(oC8@", surface);
    let edge_on = pow(1.0 - surface.facing, 2.0);
    result.colour += settings.sheen * edge_on * (surface.light + 0.05);
    if length(scale.at) > 1.0 {
        result.character = select(')', '(', scale.at.x < 0.0);
    }
    return result;
}
