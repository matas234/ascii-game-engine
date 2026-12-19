// Empties a part of the hidden render: no item, and nothing near.

struct Blank {
    @location(0) item: u32,
    @location(1) colour: vec4f,
    @location(2) normal: vec4f,
    @location(3) uv: vec2f,
}

@vertex
fn blank_vertex_main(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4f {
    // One triangle that covers the screen.
    let corner = vec2f(vec2u((vertex << 1u) & 2u, vertex & 2u));
    return vec4f(corner * 2.0 - 1.0, 1.0, 1.0);
}

@fragment
fn blank_main() -> Blank {
    return Blank(0u, vec4f(0.0), vec4f(0.0), vec2f(0.0));
}
