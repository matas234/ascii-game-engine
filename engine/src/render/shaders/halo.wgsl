// The nearest depth within a few pixels, at half size. Text reads it to keep clear
// of whatever stands in front of it.

@group(0) @binding(0) var depth_texture: texture_depth_2d;
@group(0) @binding(1) var halo: texture_storage_2d<r32float, write>;

@compute @workgroup_size(8, 8)
fn spread_depth(@builtin(global_invocation_id) at: vec3u) {
    if any(at.xy >= textureDimensions(halo)) {
        return;
    }
    let last = vec2i(textureDimensions(depth_texture)) - 1;
    var nearest = 1.0;
    for (var i = 0; i < 9; i++) {
        let step = vec2i(i % 3, i / 3) * 2 - 2;
        let pixel = clamp(vec2i(at.xy) * 2 + step, vec2i(0), last);
        nearest = min(nearest, textureLoad(depth_texture, pixel, 0));
    }
    textureStore(halo, at.xy, vec4f(nearest));
}
