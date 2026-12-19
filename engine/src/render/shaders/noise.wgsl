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

// Noise that turns into other noise each time `changes` grows by 1.
fn changing_noise(at: vec2f, changes: f32) -> f32 {
    const APART = vec2f(17.3, 9.1);
    let past = floor(changes);
    let blend = smoothstep(0.0, 1.0, changes - past);
    return mix(noise(at + past * APART), noise(at + (past + 1.0) * APART), blend);
}

// How the wind blows over a point on the ground right now, in metres a second. Gusts
// are wide fronts that travel along with it.
fn wind_at(ground: vec2f) -> vec2f {
    const WIDENING = 0.45;
    const MOST_VEER = 1.3;
    let wind = frame.wind;
    let aside = vec2f(-wind.towards.y, wind.towards.x);
    let place = vec2f(dot(ground, wind.towards), dot(ground, aside) * WIDENING)
        * wind.gusts_per_metre - vec2f(wind.travelled, 0.0);
    let gust = changing_noise(place, wind.changed) * 0.7
        + changing_noise(place * 2.7, wind.changed * 1.6) * 0.3;
    let speed = wind.strength * mix(1.0, smoothstep(0.2, 0.8, gust) * 2.0, wind.gusts);
    let swing = changing_noise(place * 0.8 + 31.7, wind.changed) * 2.0 - 1.0;
    let veer = swing * wind.volatility * MOST_VEER;
    return (wind.towards * cos(veer) + aside * sin(veer)) * speed;
}

// Noise with finer noise added on top.
fn cloudy_noise(at: vec2f) -> f32 {
    return noise(at) * 0.5 + noise(at * 2.03 + 17.1) * 0.25
        + noise(at * 4.1 + 5.3) * 0.15 + noise(at * 8.3 + 41.7) * 0.1;
}
