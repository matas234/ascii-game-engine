// What a shader gives back for each glyph, and how it joins the frame's glyphs.

struct Glyph {
    character: u32,
    // Linear RGB, light included.
    colour: vec3f,
    // 0 for none. Around 1 for a lamp.
    glow: f32,
    // Pixels from where the glyph would be, x right and y down.
    offset: vec2f,
    // Radians anticlockwise.
    turn: f32,
    // Times its usual size, 0.25 to 3.4 in steps of a fifth. Gone at 0.
    scale: f32,
    // Hides glyphs behind its ink. Others shine through each other.
    solid: bool,
}

struct Ramp {
    count: u32,
    low: vec4u,
    high: vec4u,
}

// One glyph as the text pass reads it.
struct PlacedGlyph {
    position: vec2f,
    depth: f32,
    colour: u32,
    // Character in bits 0 to 9, size in 10 and 11, scale in 12 to 15, solid in 16 and
    // turn in the rest.
    shape: u32,
    // How depth changes for each pixel right and down.
    slope: u32,
}

fn no_glyph() -> Glyph {
    return Glyph(0u, vec3f(0.0), 0.0, vec2f(0.0), 0.0, 1.0, false);
}

fn glyph_of(character: u32, colour: vec3f) -> Glyph {
    return Glyph(character, colour, 0.0, vec2f(0.0), 0.0, 1.0, false);
}

// The character a share of the way along a ramp, 0 to 1.
fn pick(ramp: Ramp, share: f32) -> u32 {
    let index = u32(clamp(share, 0.0, 0.9999) * f32(ramp.count));
    let word = index / 3u;
    let packed = select(ramp.high[word & 3u], ramp.low[word & 3u], word < 4u);
    return (packed >> (10u * (index % 3u))) & 1023u;
}

fn luminance(colour: vec3f) -> f32 {
    return dot(colour, vec3f(0.2126, 0.7152, 0.0722));
}

// The turn that lays an upright stroke such as '|' along a direction in the world.
fn turn_along(direction: vec3f) -> f32 {
    let across = dot(direction, frame.right);
    let upward = dot(direction, frame.up);
    return atan2(-across, upward);
}

fn pack_hdr(colour: vec3f) -> u32 {
    // Shared exponent, 9 bits a channel (the RGB9E5 format).
    let limited = clamp(colour, vec3f(0.0), vec3f(65408.0));
    let largest = max(max(limited.r, limited.g), limited.b);
    let exponent = max(-16.0, floor(log2(max(largest, 1e-9)))) + 16.0;
    let scale = exp2(exponent - 24.0);
    let mantissas = vec3u(min(round(limited / scale), vec3f(511.0)));
    return mantissas.r | (mantissas.g << 9u) | (mantissas.b << 18u)
        | (u32(exponent) << 27u);
}

fn pack_shape(glyph: Glyph, size: u32) -> u32 {
    let turns = fract(glyph.turn / 6.2831853);
    return (glyph.character & 1023u) | (size << 10u) | (pack_scale(glyph.scale) << 12u)
        | (u32(glyph.solid) << 16u) | (u32(turns * 32767.0) << 17u);
}

fn unpack_turn(shape: u32) -> f32 {
    return f32(shape >> 17u) / 32767.0 * 6.2831853;
}

fn is_solid(shape: u32) -> bool {
    return (shape & 0x10000u) != 0u;
}

// Quarters of a doubling as a signed number of 4 bits, so 0 is the usual size.
fn pack_scale(scale: f32) -> u32 {
    let quarters = clamp(round(log2(max(scale, 0.01)) * 4.0), -8.0, 7.0);
    return bitcast<u32>(i32(quarters)) & 15u;
}

fn unpack_scale(shape: u32) -> f32 {
    return exp2(f32(extractBits(bitcast<i32>(shape), 12u, 4u)) / 4.0);
}

// Depth change for each pixel right and down on a plane seen by the camera.
fn plane_slope(normal: vec3f) -> vec2f {
    let towards = min(dot(normal, frame.forward), -0.15);
    let metres = vec2f(-dot(normal, frame.right), dot(normal, frame.up)) / towards;
    return metres / frame.pixels_per_metre * frame.depth_per_metre;
}
