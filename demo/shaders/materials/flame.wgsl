// Fire: the shape flickers, and characters climb.

fn displace(vertex: Vertex, settings: Settings) -> Vertex {
    var out = vertex;
    let lick = noise(vertex.position.xy * 9.0 + vec2f(0.0, frame.seconds * 7.0));
    out.position += vertex.normal * (lick - 0.4) * 0.09;
    return out;
}

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    let rise = vec2f(surface.position.x, surface.position.z) * 7.0;
    let heat = noise(rise - vec2f(0.0, frame.seconds * 6.0));
    let colour = mix(surface.colour, vec3f(1.0, 0.75, 0.3), heat);
    var result = glyph_of(pick(".:*^&%#", heat), colour);
    result.glow = settings.glow * mix(0.5, 1.2, heat);
    return result;
}
