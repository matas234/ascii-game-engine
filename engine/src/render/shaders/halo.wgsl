// The depth that glyphs are tested against: the world's, brought forward around
// nearer things so that glyphs behind them keep a small gap.

@group(1) @binding(0) var depth_texture: texture_depth_2d;

// How far something must stand in front of a glyph to cut a gap into it.
const GAP_METRES = 0.3;

@vertex
fn halo_vertex_main(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4f {
    // One triangle that covers the screen.
    let corner = vec2f(vec2u((vertex << 1u) & 2u, vertex & 2u));
    return vec4f(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn halo_main(@builtin(position) at: vec4f) -> @builtin(frag_depth) f32 {
    const AROUND = array<vec2i, 8>(
        vec2i(3, 0), vec2i(-3, 0), vec2i(0, 3), vec2i(0, -3),
        vec2i(2, 2), vec2i(-2, 2), vec2i(2, -2), vec2i(-2, -2),
    );
    let pixel = vec2i(at.xy);
    let last = vec2i(textureDimensions(depth_texture)) - 1;
    var nearest = 1.0;
    for (var i = 0; i < 8; i++) {
        let beside = clamp(pixel + AROUND[i], vec2i(0), last);
        nearest = min(nearest, textureLoad(depth_texture, beside, 0));
    }
    let gap = GAP_METRES * frame.depth_per_metre;
    return min(textureLoad(depth_texture, pixel, 0), nearest + gap);
}
