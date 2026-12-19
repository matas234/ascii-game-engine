// Repeatable random numbers from 0 to 1, and smooth noise made from them.

fn scramble(value: u32) -> u32 {
    var bits = value * 747796405u + 2891336453u;
    bits = ((bits >> ((bits >> 28u) + 4u)) ^ bits) * 277803737u;
    return (bits >> 22u) ^ bits;
}

fn random(seed: u32) -> f32 {
    return f32(scramble(seed) >> 8u) / 16777216.0;
}

fn random_at(cell: vec2i) -> f32 {
    return random(bitcast<u32>(cell.x) + scramble(bitcast<u32>(cell.y)));
}

fn random_in(cell: vec3i) -> f32 {
    let layer = scramble(bitcast<u32>(cell.z));
    return random(bitcast<u32>(cell.x) + scramble(bitcast<u32>(cell.y) + layer));
}

fn noise(at: vec2f) -> f32 {
    let cell = vec2i(floor(at));
    let inside = fract(at);
    let blend = inside * inside * (3.0 - 2.0 * inside);
    let low = mix(random_at(cell), random_at(cell + vec2i(1, 0)), blend.x);
    let high = mix(
        random_at(cell + vec2i(0, 1)),
        random_at(cell + vec2i(1, 1)),
        blend.x,
    );
    return mix(low, high, blend.y);
}

// How the wind blows over a point on the ground right now. Gusts drift along with it.
fn wind_at(ground: vec2f) -> vec2f {
    let drifting = ground * 0.3 - frame.wind * frame.seconds * 0.3;
    let gust = noise(drifting) * 0.7 + noise(drifting * 2.7) * 0.3;
    return frame.wind * smoothstep(0.2, 0.9, gust) * 2.0;
}

// Noise with finer noise added on top.
fn cloudy_noise(at: vec2f) -> f32 {
    return noise(at) * 0.5 + noise(at * 2.03 + 17.1) * 0.25
        + noise(at * 4.1 + 5.3) * 0.15 + noise(at * 8.3 + 41.7) * 0.1;
}
