// Darkens rectangles of the picture behind panels. It can only take light away, so
// nothing but glyphs reaches the screen.

struct Shade {
    low: vec2f,
    high: vec2f,
    // The share of light that is left.
    light: f32,
}

@group(1) @binding(0) var<storage, read> shades: array<Shade>;
@group(1) @binding(1) var<uniform> origin: vec2f;

struct ShadeVaryings {
    @builtin(position) clip: vec4f,
    @location(0) @interpolate(flat) light: f32,
}

@vertex
fn shade_vertex_main(
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) number: u32,
) -> ShadeVaryings {
    const CORNERS = array<vec2f, 6>(
        vec2f(0, 0), vec2f(0, 1), vec2f(1, 0), vec2f(1, 0), vec2f(0, 1), vec2f(1, 1),
    );
    let shade = shades[number];
    let pixel = origin + mix(shade.low, shade.high, CORNERS[vertex]);
    let device = (pixel / vec2f(frame.size) * 2.0 - 1.0) * vec2f(1.0, -1.0);
    return ShadeVaryings(vec4f(device, 0.0, 1.0), shade.light);
}

@fragment
fn shade_main(in: ShadeVaryings) -> @location(0) vec4f {
    return vec4f(vec3f(in.light), 1.0);
}
