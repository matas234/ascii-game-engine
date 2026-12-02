@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

const BLOOM_STRENGTH: f32 = 1.0;

struct Varyings {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// One triangle that covers the whole screen.
@vertex
fn fullscreen(@builtin(vertex_index) vertex_index: u32) -> Varyings {
    let uv = vec2(f32((vertex_index << 1u) & 2u), f32(vertex_index & 2u));
    var out: Varyings;
    out.clip_position = vec4(uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
    out.uv = uv;
    return out;
}

fn source_texel() -> vec2<f32> {
    return vec2(1.0) / vec2<f32>(textureDimensions(source));
}

fn sample_offset(uv: vec2<f32>, x: f32, y: f32) -> vec3<f32> {
    return textureSample(source, source_sampler, uv + source_texel() * vec2(x, y)).rgb;
}

// Four bilinear taps average a 4x4 block of the larger level.
@fragment
fn downsample(in: Varyings) -> @location(0) vec4<f32> {
    let sum = sample_offset(in.uv, -1.0, -1.0) + sample_offset(in.uv, 1.0, -1.0)
        + sample_offset(in.uv, -1.0, 1.0) + sample_offset(in.uv, 1.0, 1.0);
    return vec4(sum * 0.25, 1.0);
}

fn tent(uv: vec2<f32>) -> vec3<f32> {
    let edges = sample_offset(uv, 0.0, -1.0) + sample_offset(uv, -1.0, 0.0)
        + sample_offset(uv, 1.0, 0.0) + sample_offset(uv, 0.0, 1.0);
    let corners = sample_offset(uv, -1.0, -1.0) + sample_offset(uv, 1.0, -1.0)
        + sample_offset(uv, -1.0, 1.0) + sample_offset(uv, 1.0, 1.0);
    return (sample_offset(uv, 0.0, 0.0) * 4.0 + edges * 2.0 + corners) / 16.0;
}

@fragment
fn upsample(in: Varyings) -> @location(0) vec4<f32> {
    return vec4(tent(in.uv), 1.0);
}

@fragment
fn composite(in: Varyings) -> @location(0) vec4<f32> {
    return vec4(tent(in.uv) * BLOOM_STRENGTH, 0.0);
}
