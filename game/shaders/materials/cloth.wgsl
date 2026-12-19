// Woven threads that ride on the cloth, which hangs and stirs in the wind.

fn displace(vertex: Vertex, settings: Settings) -> Vertex {
    var out = vertex;
    let hang = vertex.uv.y;
    let wave = sin(hang * 2.6 - frame.seconds * 2.1 + vertex.position.x * 1.7
        + vertex.position.y * 1.3);
    let wind = length(wind_at(vertex.position.xy));
    // Levels off, so a storm does not tear the cloth away.
    let gust = 0.3 + wind / (1.0 + wind * 0.2);
    out.position += vertex.normal * wave * hang * gust * settings.flutter;
    return out;
}

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    var result = shaded(" .:;=ixX%#", surface);
    result.turn = surface.turn;
    return result;
}
