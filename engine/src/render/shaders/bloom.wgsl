// Spreads light that is brighter than white, then shows the picture.

struct Screen {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var bloom: texture_2d<f32>;
@group(0) @binding(2) var linear_sampler: sampler;
// The top left corner of the screen in the picture.
@group(0) @binding(3) var<uniform> corner: vec2f;

const BLOOM_STRENGTH = 0.22;


@vertex
fn fullscreen_main(@builtin(vertex_index) vertex: u32) -> Screen {
    // One triangle that covers the screen.
    let uv = vec2f(vec2u((vertex << 1u) & 2u, vertex & 2u));
    return Screen(vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), uv);
}

fn box_of_four(uv: vec2f, reach: f32) -> vec3f {
    let texel = reach / vec2f(textureDimensions(source));
    return (textureSampleLevel(source, linear_sampler, uv + texel, 0.0).rgb
        + textureSampleLevel(source, linear_sampler, uv - texel, 0.0).rgb
        + textureSampleLevel(source, linear_sampler, uv + texel * vec2f(1, -1), 0.0).rgb
        + textureSampleLevel(source, linear_sampler, uv + texel * vec2f(-1, 1), 0.0).rgb)
        * 0.25;
}

@fragment
fn bright_main(in: Screen) -> @location(0) vec4f {
    // Cut off before averaging, so a thin bright stroke still counts.
    let texel = 0.5 / vec2f(textureDimensions(source));
    var total = vec3f(0.0);
    for (var i = 0u; i < 4u; i++) {
        let corner = vec2f(vec2u(i & 1u, i >> 1u)) * 2.0 - 1.0;
        let uv = in.uv + corner * texel;
        let colour = textureSampleLevel(source, linear_sampler, uv, 0.0).rgb;
        let largest = max(max(colour.r, colour.g), colour.b);
        total += colour * saturate((largest - 1.0) / max(largest, 1e-4));
    }
    return vec4f(total * 0.25, 1.0);
}

@fragment
fn shrink_main(in: Screen) -> @location(0) vec4f {
    return vec4f(box_of_four(in.uv, 1.0), 1.0);
}

@fragment
fn grow_main(in: Screen) -> @location(0) vec4f {
    return vec4f(box_of_four(in.uv, 0.75), 1.0);
}

@fragment
fn show_main(in: Screen) -> @location(0) vec4f {
    let pixel = in.clip.xy + corner;
    let uv = pixel / vec2f(textureDimensions(source));
    let sharp = textureLoad(source, vec2i(pixel), 0).rgb;
    let soft = textureSampleLevel(bloom, linear_sampler, uv, 0.0).rgb;
    let total = sharp + soft * BLOOM_STRENGTH;
    // Very bright colours lean towards white instead of clipping to one channel.
    let excess = max(max(max(total.r, total.g), total.b) - 1.0, 0.0);
    return vec4f(total + excess * 0.12, 1.0);
}
