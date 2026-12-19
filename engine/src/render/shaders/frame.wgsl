// What every pass may read: the camera, the items drawn, materials and lights.

struct Wind {
    // Along the ground, 1 long.
    towards: vec2f,
    // Metres a second, on average.
    strength: f32,
    gusts: f32,
    volatility: f32,
    gusts_per_metre: f32,
    // How many gusts have passed over a point.
    travelled: f32,
    // How many times the pattern of gusts has turned into another one.
    changed: f32,
}

// Far out in the world, f32 is too coarse to multiply places by a matrix. So the
// matrices, the eye, the mirrors and the items have local points, which count from
// `origin`. Everything else is in the world.
struct Frame {
    view_projection: mat4x4f,
    inverse_view_projection: mat4x4f,
    shadow_projection: mat4x4f,
    right: vec3f,
    seconds: f32,
    up: vec3f,
    pixels_per_metre: f32,
    forward: vec3f,
    // Depth-buffer units to a metre into the screen, when orthographic.
    depth_per_metre: f32,
    eye: vec3f,
    light_count: u32,
    sun_direction: vec3f,
    glyph_capacity: u32,
    sun_colour: vec3f,
    anchor_capacity: u32,
    ambient: vec3f,
    // World units one shadow map texel covers.
    shadow_texel: f32,
    ground_ambient: vec3f,
    orthographic: u32,
    size: vec2u,
    padding: vec2u,
    // Whole metres, near what the camera looks at.
    origin: vec3f,
    more_padding: u32,
    wind: Wind,
    mirror_planes: array<vec4f, 4>,
    field_areas: array<vec4f, 16>,
}

// One part of one object.
struct Item {
    // The rows of the matrix from the model to local points.
    rows: array<vec4f, 3>,
    grid_origin: vec2i,
    material: u32,
    first_joint: u32,
    object: u32,
    // One more than the mirror this is an image in, or 0.
    mirror: u32,
    // How many metres of the world one metre of a portrait takes up. 0 for what is not
    // in a portrait.
    portrait_metre: f32,
    // Its layer in `textures`. From `FLAT_COLOUR` on, its low bytes are an sRGB colour.
    texture: u32,
    // Pixels of the page from where the item was drawn to where its glyphs go.
    nudge: vec2f,
    padding: vec2u,
}

struct MaterialRecord {
    cell: vec2u,
    kind: u32,
    settings: u32,
    glyph_layout: u32,
    outline: u32,
    size: u32,
    is_mirror: u32,
}

struct Light {
    position: vec3f,
    radius: f32,
    colour: vec3f,
    casts_shadows: u32,
}

struct JointMatrix {
    rows: array<vec4f, 3>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<storage, read> items: array<Item>;
@group(0) @binding(2) var<storage, read> materials: array<MaterialRecord>;
@group(0) @binding(3) var<storage, read> settings_words: array<u32>;
@group(0) @binding(4) var<storage, read> lights: array<Light>;
@group(0) @binding(5) var<storage, read> joints: array<JointMatrix>;
@group(0) @binding(6) var field_layers: texture_2d_array<f32>;
@group(0) @binding(7) var linear_sampler: sampler;
@group(0) @binding(8) var textures: texture_2d_array<f32>;
@group(0) @binding(9) var repeat_sampler: sampler;

const NO_JOINTS = 0xffffffffu;
// As in `texture_pool.rs`.
const FLAT_COLOUR = 0x80000000u;
const LAYOUT_GRID = 0u;
const LAYOUT_SURFACE = 1u;
const LAYOUT_BARE = 2u;

fn transform_point(rows: array<vec4f, 3>, point: vec3f) -> vec3f {
    let place = vec4f(point, 1.0);
    return vec3f(dot(rows[0], place), dot(rows[1], place), dot(rows[2], place));
}

fn transform_direction(rows: array<vec4f, 3>, direction: vec3f) -> vec3f {
    let place = vec4f(direction, 0.0);
    return vec3f(dot(rows[0], place), dot(rows[1], place), dot(rows[2], place));
}

fn pixel_to_world(pixel: vec2f, depth: f32) -> vec3f {
    let clip = (pixel / vec2f(frame.size) * 2.0 - 1.0) * vec2f(1.0, -1.0);
    let point = frame.inverse_view_projection * vec4f(clip, depth, 1.0);
    return point.xyz / point.w + frame.origin;
}

// Pixels from the top left, and depth.
fn world_to_pixel(point: vec3f) -> vec3f {
    let clip = frame.view_projection * vec4f(point - frame.origin, 1.0);
    let device = clip.xyz / clip.w;
    let screen = (device.xy * vec2f(0.5, -0.5) + 0.5) * vec2f(frame.size);
    return vec3f(screen, device.z);
}

// A field's value under a point on the ground. Zero outside the field.
fn field(layer: u32, ground: vec2f) -> vec4f {
    let area = frame.field_areas[layer];
    let uv = (ground - area.xy) / (area.zw - area.xy);
    if any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) {
        return vec4f(0.0);
    }
    return textureSampleLevel(field_layers, linear_sampler, uv, layer, 0.0);
}

// The slope of a field's first channel, per metre.
fn field_slope(layer: u32, ground: vec2f) -> vec2f {
    let area = frame.field_areas[layer];
    let cell = (area.zw - area.xy) / vec2f(textureDimensions(field_layers));
    let along_x = field(layer, ground + vec2f(cell.x, 0.0)).x
        - field(layer, ground - vec2f(cell.x, 0.0)).x;
    let along_y = field(layer, ground + vec2f(0.0, cell.y)).x
        - field(layer, ground - vec2f(0.0, cell.y)).x;
    return vec2f(along_x, along_y) / (2.0 * cell);
}
