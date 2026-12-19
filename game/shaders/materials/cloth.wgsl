// Woven threads that ride on the cloth, which hangs and stirs in the wind.

fn displace(vertex: Vertex, settings: Settings) -> Vertex {
    var out = vertex;
    let hang = vertex.uv.y;
    let wave = sin(hang * 2.6 - frame.seconds * 2.1 + vertex.position.x * 1.7
        + vertex.position.y * 1.3);
    let gust = 0.3 + length(wind_at(vertex.position.xy));
    out.position += vertex.normal * wave * hang * gust * settings.flutter;
    return out;
}

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    var result = shaded(" .:;=ixX%#", surface);
    result.turn = surface.turn;
    return result;
}
