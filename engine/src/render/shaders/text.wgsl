// Draws every glyph as one quad. Glyphs blend by keeping the brighter value, so
// the order they were made in makes no difference.

struct SizeInfo {
    // The cell in pixels.
    cell: vec2f,
    // One character's tile in the atlas, in texels of its largest level.
    tile: vec2f,
    // From a tile's corner to its cell's corner.
    margin: vec2f,
    tiles_per_row: u32,
    padding: u32,
}

struct TextInfo {
    sizes: array<SizeInfo, 4>,
}

@group(1) @binding(0) var<storage, read> placed_glyphs: array<PlacedGlyph>;
@group(1) @binding(1) var<uniform> info: TextInfo;
@group(1) @binding(2) var atlas: texture_2d_array<f32>;
@group(1) @binding(3) var halo: texture_2d<f32>;

const TEXELS_PER_PIXEL = 4.0;
// How much nearer than a glyph something must be to cut into it, in metres.
const HALO_METRES = 0.3;
const BIAS_METRES = 0.05;

struct TextVaryings {
    @builtin(position) clip: vec4f,
    @location(0) texel: vec2f,
    @location(1) @interpolate(flat) colour: vec3f,
    @location(2) @interpolate(flat) layer: u32,
    @location(3) @interpolate(flat) level: f32,
}

fn unpack_hdr(packed: u32) -> vec3f {
    let mantissas = vec3u(packed, packed >> 9u, packed >> 18u) & vec3u(511u);
    return vec3f(mantissas) * exp2(f32(packed >> 27u) - 24.0);
}

@vertex
fn vertex_main(@builtin(vertex_index) vertex: u32) -> TextVaryings {
    const CORNERS = array<vec2f, 6>(
        vec2f(-0.5, -0.5), vec2f(0.5, -0.5), vec2f(0.5, 0.5),
        vec2f(-0.5, -0.5), vec2f(0.5, 0.5), vec2f(-0.5, 0.5),
    );
    let placed = placed_glyphs[vertex / 6u];
    let character = placed.shape & 1023u;
    let layer = (placed.shape >> 10u) & 3u;
    let turn = f32(placed.shape >> 16u) / 65535.0 * 6.2831853;
    let size = info.sizes[layer];
    // One pixel more on each side leaves room for smooth edges.
    let corner = CORNERS[vertex % 6u] * (size.cell + 2.0);
    let cosine = cos(turn);
    let sine = sin(turn);
    let turned = vec2f(
        corner.x * cosine + corner.y * sine,
        corner.y * cosine - corner.x * sine,
    );
    let pixel = placed.position + turned;
    let slope = unpack2x16float(placed.slope) / 1024.0;
    let depth = placed.depth + dot(turned, slope)
        - BIAS_METRES * frame.depth_per_metre;

    let tile = vec2f(
        f32(character % size.tiles_per_row),
        f32(character / size.tiles_per_row),
    );
    var out: TextVaryings;
    let device = (pixel / vec2f(frame.size) * 2.0 - 1.0) * vec2f(1.0, -1.0);
    out.clip = vec4f(device, saturate(depth), 1.0);
    out.texel = tile * size.tile + size.margin
        + (corner + size.cell / 2.0) * TEXELS_PER_PIXEL;
    out.colour = unpack_hdr(placed.colour);
    out.layer = layer;
    // Level 2 has one texel for each pixel, which is exact for a glyph that is
    // upright and on whole pixels. Others look sharper a little above it.
    let is_exact = turn == 0.0 && all(fract(placed.position) == vec2f(0.0));
    out.level = select(1.4, 2.0, is_exact);
    return out;
}

@fragment
fn fragment_main(in: TextVaryings) -> @location(0) vec4f {
    let uv = in.texel / vec2f(textureDimensions(atlas));
    let ink = textureSampleLevel(atlas, linear_sampler, uv, in.layer, in.level).r;
    let covering = textureLoad(halo, vec2i(in.clip.xy) / 2, 0).r;
    let gap = HALO_METRES * frame.depth_per_metre;
    let is_cut = covering < in.clip.z - gap;
    return vec4f(select(in.colour * ink, vec3f(0.0), is_cut), 1.0);
}
