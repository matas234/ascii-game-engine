// Runs one step of a field, or blends in what touched it.

struct Stamp {
    value: vec4f,
    position: vec2f,
    radius: f32,
    padding: f32,
}

struct FieldStep {
    layer: u32,
    settings: u32,
    stamp_count: u32,
    metres_per_cell: f32,
}

@group(1) @binding(0) var next: texture_storage_2d<rgba16float, write>;
@group(1) @binding(1) var<storage, read> stamps: array<Stamp>;
@group(1) @binding(2) var<uniform> field_step: FieldStep;

fn cell_at(at: vec2i) -> vec4f {
    let last = vec2i(textureDimensions(field_layers)) - 1;
    let inside = clamp(at, vec2i(0), last);
    return textureLoad(field_layers, inside, field_step.layer, 0);
}

fn neighbour(at: vec2i, offset: vec2i) -> vec4f {
    return cell_at(at + offset);
}

// The point on the ground under the middle of a cell.
fn ground_at(at: vec2i) -> vec2f {
    let area = frame.field_areas[field_step.layer];
    let uv = (vec2f(at) + 0.5) / vec2f(textureDimensions(field_layers).xy);
    return mix(area.xy, area.zw, uv);
}

@compute @workgroup_size(8, 8)
fn step_main(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    let settings = load_settings(field_step.settings);
    textureStore(next, at, step(at, cell_at(at), settings));
}

@compute @workgroup_size(8, 8)
fn stamp_main(@builtin(global_invocation_id) id: vec3u) {
    let at = vec2i(id.xy);
    let ground = ground_at(at);
    var value = cell_at(at);
    for (var i = 0u; i < field_step.stamp_count; i++) {
        let away = distance(ground, stamps[i].position) / stamps[i].radius;
        let strength = 1.0 - smoothstep(0.3, 1.0, away);
        value = mix(value, stamps[i].value, strength);
    }
    textureStore(next, at, value);
}
