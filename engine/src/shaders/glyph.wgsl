struct Globals {
    view_projection: mat4x4<f32>,
    cell_world_size: vec2<f32>,
    cell_uv_size: vec2<f32>,
    anchor: vec2<f32>,
    atlas_columns: u32,
    distance_range: f32,
    character_box: vec4<f32>,
    // World directions of the screen's right and up. Quads lie along them, so
    // glyphs face the camera at any pitch.
    screen_right: vec4<f32>,
    screen_up: vec4<f32>,
    // How far a glyph may be behind the nearest occluder and still show, in
    // clip-space depth.
    occlusion_bias: f32,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var atlas_sampler: sampler;
@group(1) @binding(0) var occluder_depth: texture_depth_2d;

struct Instance {
    @location(0) position: vec3<f32>,
    @location(1) scale: f32,
    @location(2) colour: vec4<f32>,
    @location(3) glow_colour: vec4<f32>,
    @location(4) background: vec4<f32>,
    @location(5) rotation: f32,
    @location(6) glyph_index: u32,
    @location(7) glow: f32,
};

struct Varyings {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) atlas_uv: vec2<f32>,
    @location(1) corner: vec2<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) glow_colour: vec3<f32>,
    @location(4) glow: f32,
    @location(5) background: vec4<f32>,
};

struct Targets {
    @location(0) colour: vec4<f32>,
    @location(1) emissive: vec4<f32>,
};

const QUAD_CORNERS = array<vec2<f32>, 6>(
    vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
    vec2(0.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0),
);

fn rotate(point: vec2<f32>, angle: f32) -> vec2<f32> {
    let cosine = cos(angle);
    let sine = sin(angle);
    return vec2(point.x * cosine - point.y * sine, point.x * sine + point.y * cosine);
}

fn atlas_cell_origin(glyph_index: u32) -> vec2<f32> {
    let column = glyph_index % globals.atlas_columns;
    let row = glyph_index / globals.atlas_columns;
    return vec2(f32(column), f32(row));
}

// Whether an occluder is nearer than the glyph's anchor. Anchors off the
// screen have no occluder depth, so they show.
fn is_hidden(anchor: vec4<f32>) -> bool {
    let device = anchor.xyz / anchor.w;
    if any(abs(device.xy) > vec2(1.0)) {
        return false;
    }
    let size = vec2<f32>(textureDimensions(occluder_depth));
    let pixel = (device.xy * vec2(0.5, -0.5) + 0.5) * size;
    let texel = vec2<u32>(min(pixel, size - 1.0));
    let nearest = textureLoad(occluder_depth, texel, 0);
    return device.z - globals.occlusion_bias > nearest;
}

@vertex
fn vertex_main(
    @builtin(vertex_index) vertex_index: u32,
    instance: Instance,
) -> Varyings {
    let corner = QUAD_CORNERS[vertex_index];
    let local = (corner * globals.cell_world_size - globals.anchor) * instance.scale;
    let offset = rotate(local, instance.rotation);
    let world = instance.position
        + globals.screen_right.xyz * offset.x
        + globals.screen_up.xyz * offset.y;
    let cell_origin = atlas_cell_origin(instance.glyph_index);
    var out: Varyings;
    out.clip_position = globals.view_projection * vec4(world, 1.0);
    // A hidden glyph is dropped whole, never cut by the occluder's edge.
    if is_hidden(globals.view_projection * vec4(instance.position, 1.0)) {
        out.clip_position = vec4(2.0, 2.0, 2.0, 1.0);
    }
    out.atlas_uv = (cell_origin + corner) * globals.cell_uv_size;
    out.corner = corner;
    out.colour = instance.colour;
    out.glow_colour = instance.glow_colour.rgb;
    out.glow = instance.glow;
    out.background = instance.background;
    return out;
}

fn median(channels: vec3<f32>) -> f32 {
    let low = min(channels.r, channels.g);
    let high = max(channels.r, channels.g);
    return max(low, min(high, channels.b));
}

// The MSDF keeps corners sharp but has stray lines away from the glyph, where one
// channel is saturated and another crosses 0.5. Only the band within a texel of the
// edge uses it; everywhere else uses the true distance stored in alpha.
fn field_distance(atlas_uv: vec2<f32>) -> f32 {
    let distances = textureSample(atlas, atlas_sampler, atlas_uv);
    let true_distance = distances.a;
    let one_texel = 1.0 / globals.distance_range;
    let near_edge = median(distances.rgb);
    let lowest = true_distance - one_texel;
    let clamped = clamp(near_edge, lowest, true_distance + one_texel);
    return select(true_distance, clamped, abs(true_distance - 0.5) <= one_texel);
}

// Converts the distance range from atlas texels to screen pixels, so edges stay
// one pixel wide at any size.
fn coverage(atlas_uv: vec2<f32>) -> f32 {
    let unit_range = vec2(globals.distance_range) / vec2<f32>(textureDimensions(atlas));
    let screen_texel_size = vec2(1.0) / fwidth(atlas_uv);
    let screen_range = max(0.5 * dot(unit_range, screen_texel_size), 1.0);
    return clamp(screen_range * (field_distance(atlas_uv) - 0.5) + 0.5, 0.0, 1.0);
}

fn background_alpha(in: Varyings) -> f32 {
    let inside = all(in.corner >= globals.character_box.xy)
        && all(in.corner <= globals.character_box.zw);
    return select(0.0, in.background.a, inside);
}

@fragment
fn fragment_main(in: Varyings) -> Targets {
    let ink = coverage(in.atlas_uv) * in.colour.a;
    let fill = background_alpha(in) * (1.0 - ink);
    let alpha = ink + fill;
    if alpha < 1.0 / 255.0 {
        discard;
    }
    var out: Targets;
    out.colour = vec4(in.colour.rgb * ink + in.background.rgb * fill, alpha);
    out.emissive = vec4(in.glow_colour * in.glow * ink, 0.0);
    return out;
}
