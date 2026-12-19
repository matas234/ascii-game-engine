// Light arriving at a point. Worked out once per glyph, not per pixel.

@group(1) @binding(0) var item_texture: texture_2d<u32>;
@group(1) @binding(1) var colour_texture: texture_2d<f32>;
@group(1) @binding(2) var normal_texture: texture_2d<f32>;
@group(1) @binding(3) var uv_texture: texture_2d<f32>;
@group(1) @binding(4) var depth_texture: texture_depth_2d;
@group(1) @binding(5) var shadow_map: texture_depth_2d;
@group(1) @binding(6) var shadow_sampler: sampler_comparison;

// Set while working on a portrait, which has light and axes of its own. Its x axis
// points right, y into the screen and z up, so it looks the same from everywhere.
var<private> is_portrait = false;
// How many metres of the world one metre of the thing being drawn takes up.
var<private> metre = 1.0;

fn begin_item(item: Item) {
    is_portrait = item.portrait_metre > 0.0;
    metre = select(1.0, item.portrait_metre, is_portrait);
}

fn portrait_direction(direction: vec3f) -> vec3f {
    return vec3f(
        dot(direction, frame.right),
        dot(direction, frame.forward),
        dot(direction, frame.up),
    );
}

const SHADOW_STEPS = 20;
const SHADOW_REACH = 6.0;
// A point this far behind the nearest surface is taken to be free air, because
// the depth buffer does not know how thick things are.
const SURFACE_THICKNESS = 0.9;

fn is_on_screen(pixel: vec2f) -> bool {
    return all(pixel >= vec2f(0.0)) && all(pixel < vec2f(frame.size));
}

// Metres the point is behind the surface the camera sees at its pixel.
fn metres_hidden(point: vec3f) -> f32 {
    let at = world_to_pixel(point);
    if !is_on_screen(at.xy) {
        return -1.0;
    }
    let nearest = textureLoad(depth_texture, vec2i(at.xy), 0);
    if frame.orthographic == 1u {
        return (at.z - nearest) / frame.depth_per_metre;
    }
    let surface = pixel_to_world(at.xy, nearest);
    return dot(point - surface, frame.forward);
}

fn sun_shadow(position: vec3f, normal: vec3f) -> f32 {
    let lifted = position + normal * frame.shadow_texel * 1.5;
    let at = frame.shadow_projection * vec4f(lifted - frame.origin, 1.0);
    let uv = at.xy * vec2f(0.5, -0.5) + 0.5;
    if any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) {
        return 1.0;
    }
    let texel = 0.75 / vec2f(textureDimensions(shadow_map));
    var light = 0.0;
    for (var i = 0u; i < 4u; i++) {
        let corner = vec2f(vec2u(i & 1u, i >> 1u)) * 2.0 - 1.0;
        let depth = at.z - 0.0008;
        light += textureSampleCompareLevel(
            shadow_map, shadow_sampler, uv + corner * texel, depth,
        );
    }
    return light * 0.25;
}

// Walks from the point to the light through the depth buffer.
fn light_shadow(position: vec3f, normal: vec3f, light_position: vec3f) -> f32 {
    let start = position + normal * 0.06;
    let path = light_position - start;
    let reach = min(length(path), SHADOW_REACH);
    let direction = normalize(path);
    for (var i = 1; i <= SHADOW_STEPS; i++) {
        // Short steps first, to catch what stands right next to the point.
        let share = f32(i) / f32(SHADOW_STEPS + 1);
        let hidden = metres_hidden(start + direction * reach * share * share);
        if hidden > 0.05 && hidden < SURFACE_THICKNESS {
            return 0.0;
        }
    }
    return 1.0;
}

fn one_light(light: Light, position: vec3f, normal: vec3f) -> vec3f {
    let path = light.position - position;
    let metres = length(path);
    if metres >= light.radius {
        return vec3f(0.0);
    }
    // Wraps round a little, because a torch is bigger than a point.
    let facing = saturate((dot(normal, path / metres) + 0.25) / 1.25);
    // Inverse square, brought down to zero at the light's radius.
    let edge = saturate(1.0 - pow(metres / light.radius, 4.0));
    let falloff = edge * edge / (metres * metres + 0.4);
    let light_in = light.colour * facing * falloff;
    if light.casts_shadows == 0u || max(light_in.r, light_in.g) < 0.004 {
        return light_in;
    }
    return light_in * light_shadow(position, normal, light.position);
}

// The same wherever the object and the camera are: one lamp over the viewer's left
// shoulder and a faint one behind the object, which draws its edge.
fn portrait_light(normal: vec3f) -> vec3f {
    let lamp = normalize(vec3f(-0.5, -0.8, 0.6));
    let rim = normalize(vec3f(0.8, 0.4, 0.3));
    return vec3f(0.22, 0.23, 0.27)
        + vec3f(1.25, 1.15, 1.0) * saturate(dot(normal, lamp))
        + vec3f(0.25, 0.35, 0.6) * saturate(dot(normal, rim));
}

fn light_at(position: vec3f, normal: vec3f) -> vec3f {
    if is_portrait {
        return portrait_light(normal);
    }
    let up = normal.z * 0.5 + 0.5;
    var total = mix(frame.ground_ambient, frame.ambient, up);
    let sun = saturate(dot(normal, -frame.sun_direction));
    if sun > 0.0 {
        total += frame.sun_colour * sun * sun_shadow(position, normal);
    }
    for (var i = 0u; i < frame.light_count; i++) {
        total += one_light(lights[i], position, normal);
    }
    return total;
}

// How open the surroundings are, from 0 in a corner to 1 in the open.
fn openness(position: vec3f, normal: vec3f, seed: u32) -> f32 {
    const ASIDE = vec3f(0.31, 0.53, 0.79);
    let in_portrait = mat3x3f(frame.right, frame.forward, frame.up) * ASIDE;
    let tangent = normalize(cross(normal, select(ASIDE, in_portrait, is_portrait)));
    var blocked = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let angle = (f32(i) + 0.5) * 0.7853982;
        let side = tangent * cos(angle) + cross(normal, tangent) * sin(angle);
        let reach = select(0.35, 0.8, (i & 1u) == 1u);
        let away = (normal * 0.55 + side) * reach * metre;
        let hidden = metres_hidden(position + away) / metre;
        blocked += select(0.0, 1.0, hidden > 0.04 && hidden < 1.5);
    }
    return 1.0 - blocked / 8.0;
}

// The lit colour the camera sees at a pixel.
fn lit_pixel(pixel: vec2i) -> vec3f {
    let depth = textureLoad(depth_texture, pixel, 0);
    let position = pixel_to_world(vec2f(pixel) + 0.5, depth);
    let normal = normalize(textureLoad(normal_texture, pixel, 0).xyz);
    let colour = textureLoad(colour_texture, pixel, 0).rgb;
    return colour * light_at(position, normal);
}

// What a ray from `position` meets on screen. Alpha is 0 if it meets nothing.
fn trace(position: vec3f, direction: vec3f, reach: f32) -> vec4f {
    const STEPS = 40;
    var before = 0.0;
    for (var i = 1; i <= STEPS; i++) {
        let along = reach * pow(f32(i) / f32(STEPS), 1.5);
        let hidden = metres_hidden(position + direction * along);
        if hidden > 0.0 && hidden < max(0.6, (along - before) * 1.5) {
            let at = world_to_pixel(position + direction * along);
            return vec4f(lit_pixel(vec2i(at.xy)), 1.0 - along / reach);
        }
        before = along;
    }
    return vec4f(0.0);
}
