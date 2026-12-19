// Places every particle of the live bursts of one kind and shades the ones that can be
// seen.

struct Particle {
    // Where the burst went off.
    origin: vec3f,
    // Its own at the start, in metres a second.
    velocity: vec3f,
    // Seconds since it flew off.
    age: f32,
    // The share of its life that is over, 0 to 1.
    share: f32,
    // A random number from 0 to 1 that stays with this particle.
    seed: f32,
    other_seed: f32,
}

struct Mote {
    particle: Particle,
    // Where `place` put it.
    position: vec3f,
}

struct StoredBurst {
    origin: vec3f,
    started: f32,
    velocity: vec3f,
    spread: f32,
    count: u32,
    seed: u32,
    padding: vec2u,
}

struct BurstKind {
    settings: u32,
    size: u32,
    seconds: f32,
    padding: u32,
}

@group(3) @binding(0) var<storage, read> bursts: array<StoredBurst>;
@group(3) @binding(1) var<uniform> kind: BurstKind;

// Where something thrown gets to. `gravity` is in metres a second squared, and `drag` is
// the share of its speed that the air takes each second.
fn thrown(particle: Particle, gravity: f32, drag: f32) -> vec3f {
    // Solves dv/dt = g - k v. Without a little drag it would divide by zero.
    let k = max(drag, 0.01);
    let falling = vec3f(0.0, 0.0, -gravity / k);
    let slowed = (1.0 - exp(-k * particle.age)) / k;
    return particle.origin + (particle.velocity - falling) * slowed
        + falling * particle.age;
}

// Spread evenly through a ball with a radius of 1.
fn in_ball(seed: u32) -> vec3f {
    let height = random(seed) * 2.0 - 1.0;
    let angle = random(seed ^ 0x2545f491u) * 6.2831853;
    let across = sqrt(1.0 - height * height);
    let direction = vec3f(cos(angle) * across, sin(angle) * across, height);
    return direction * pow(random(seed ^ 0x9e3779b9u), 1.0 / 3.0);
}

@compute @workgroup_size(64)
fn shade_burst(
    @builtin(workgroup_id) group: vec3u,
    @builtin(local_invocation_index) local: u32,
) {
    let burst = bursts[group.y];
    let index = group.x * 64u + local;
    let age = frame.seconds - burst.started;
    if index >= burst.count || age < 0.0 || age >= kind.seconds {
        return;
    }
    let seed = scramble(burst.seed) + index;
    let particle = Particle(
        burst.origin,
        burst.velocity + in_ball(seed) * burst.spread,
        age,
        age / kind.seconds,
        random(seed ^ 0x5bd1e995u),
        random(seed ^ 0x1b873593u),
    );
    let settings = load_settings(kind.settings);
    let position = place(particle, settings);
    let at = world_to_pixel(position);
    if !is_on_screen(at.xy) || metres_hidden(position) > 0.0 {
        return;
    }
    let result = glyph(Mote(particle, position), settings);
    emit(result, at.xy, at.z, -frame.forward, kind.size);
}
