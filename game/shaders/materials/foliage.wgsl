// Leaves in clumps that stir in the wind.

fn displace(vertex: Vertex, settings: Settings) -> Vertex {
    var out = vertex;
    let wind = wind_at(vertex.position.xy);
    // Levels off, so a storm does not blow the crown off its trunk.
    let push = wind / (1.0 + length(wind) * 0.2) * settings.sway;
    out.position += vec3f(push, 0.0) * 0.08;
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
    return result;
}
