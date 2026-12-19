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
// Left, top, right and bottom of each character's ink, in pixels from the cell's top
// left corner. 1024 for each size.
@group(1) @binding(3) var<storage, read> ink_boxes: array<vec4f>;
@group(1) @binding(4) var<uniform> placement: Placement;

// As in `text_pass.rs`.
const GLYPHS_IN_BATCH = 4096u;
const TEXELS_PER_PIXEL = 4.0;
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

fn glyph_at(vertex: u32, batch: u32) -> PlacedGlyph {
    return placed_glyphs[batch * GLYPHS_IN_BATCH + vertex / 4u];
}

// One corner of a glyph's quad, which reaches `gap` pixels of the page past its ink.
fn corner_of(placed: PlacedGlyph, vertex: u32, gap: f32) -> TextVaryings {
    let character = placed.shape & 1023u;
    let layer = (placed.shape >> 10u) & 3u;
    let turn = unpack_turn(placed.shape);
    let scale = unpack_scale(placed.shape);
    let size = info.sizes[layer];
    let shown_scale = scale * placement.magnification;
    let middle = page_to_picture(placement, placed.position);
    // Half a pixel more on each side leaves room for the smooth edges of a turned glyph.
    let is_exact = turn == 0.0 && shown_scale == 1.0 && all(fract(middle) == vec2f(0.0));
    let room = select(1.0 / shown_scale, 0.0, is_exact) + 2.0 * gap / scale;
    let ink = ink_boxes[layer * 1024u + character];
    let side = vec2f(vec2u(vertex & 1u, (vertex >> 1u) & 1u));
    let corner = mix(ink.xy, ink.zw, side) - size.cell / 2.0 + (side - 0.5) * room;
    let cosine = cos(turn);
    let sine = sin(turn);
    let turned = vec2f(
        corner.x * cosine + corner.y * sine,
        corner.y * cosine - corner.x * sine,
    ) * scale;
    let pixel = middle + turned * placement.magnification;
    let slope = unpack2x16float(placed.slope) / 1024.0;
    let depth = placed.depth + dot(turned, slope)
        - BIAS_METRES * frame.depth_per_metre;

    let tile = vec2f(
        f32(character % size.tiles_per_row),
        f32(character / size.tiles_per_row),
    );
    var out: TextVaryings;
    out.clip = vec4f(picture_to_clip(placement, pixel), saturate(depth), 1.0);
    out.texel = tile * size.tile + size.margin
        + (corner + size.cell / 2.0) * TEXELS_PER_PIXEL;
    out.colour = unpack_hdr(placed.colour);
    out.layer = layer;
    // Level 2 has one texel for each pixel, which is exact for a glyph that is
    // upright and on whole pixels. Others look sharper a little above it.
    out.level = select(max(1.4 - log2(shown_scale), 0.0), 2.0, is_exact);
    return out;
}

@vertex
fn vertex_main(
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) batch: u32,
) -> TextVaryings {
    return corner_of(glyph_at(vertex, batch), vertex, 0.0);
}

// Solid glyphs first go into the depth alone, a little behind themselves so that they
// do not hide their own ink.
@vertex
fn solid_vertex_main(
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) batch: u32,
) -> TextVaryings {
    const GAP_PIXELS = 1.0;
    const BEHIND_METRES = 0.02;
    let placed = glyph_at(vertex, batch);
    if !is_solid(placed.shape) {
        // All corners in one point draw nothing.
        return TextVaryings();
    }
    var out = corner_of(placed, vertex, GAP_PIXELS);
    out.clip.z = saturate(out.clip.z + BEHIND_METRES * frame.depth_per_metre);
    return out;
}

@fragment
fn solid_main(in: TextVaryings) {
    // At one texel to a pixel the ink's edge is soft, which leaves a thin dark gap.
    const SOFT_LEVEL = 2.0;
    const LEAST_INK = 0.03;
    let uv = in.texel / vec2f(textureDimensions(atlas));
    if textureSampleLevel(atlas, linear_sampler, uv, in.layer, SOFT_LEVEL).r < LEAST_INK {
        discard;
    }
}

@fragment
fn fragment_main(in: TextVaryings) -> @location(0) vec4f {
    let uv = in.texel / vec2f(textureDimensions(atlas));
    let ink = textureSampleLevel(atlas, linear_sampler, uv, in.layer, in.level).r;
    return vec4f(in.colour * ink, 1.0);
}
