// Leaves in clumps that stir in the wind.

fn displace(vertex: Vertex, settings: Settings) -> Vertex {
    var out = vertex;
    let gust = sin(frame.seconds * 1.3 + vertex.position.x * 0.7 + vertex.position.y);
    out.position += vec3f(0.06, 0.03, 0.0) * gust * settings.sway;
    return out;
}

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    let clump = noise(surface.position.xy * 5.0 + surface.position.z * 4.0);
    var leaf = surface;
    leaf.light *= mix(0.35, 1.7, clump) * mix(0.7, 1.3, surface.seed);
    var result = shaded(" .'`,*%&8@", leaf);
    if surface.other_seed > 0.9 {
        result.character = '"';
    }
    let rustle = sin(frame.seconds * 1.7 + surface.position.x * 2.0);
    result.offset = vec2f(rustle * settings.sway, 0.0);
    return result;
}
