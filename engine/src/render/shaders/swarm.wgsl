// Places every glyph of a swarm and shades the ones that can be seen.

struct Root {
    position: vec3f,
    normal: vec3f,
    colour: vec3f,
    // A random number from 0 to 1 that stays with this glyph.
    seed: f32,
    other_seed: f32,
    index: u32,
    seconds: f32,
}

struct Mote {
    root: Root,
    // Where `place` put it.
    position: vec3f,
}

struct StoredRoot {
    position: vec3f,
    colour: u32,
    normal: vec3f,
    padding: u32,
}

struct Swarm {
    count: u32,
    settings: u32,
    size: u32,
    seed: u32,
    // Where the roots count from.
    place: vec3f,
    padding: u32,
}

@group(3) @binding(0) var<storage, read> stored_roots: array<StoredRoot>;
@group(3) @binding(1) var<uniform> swarm: Swarm;

// A mote this little behind a surface still shows, such as a blade at its root.
const ROOTED_METRES = 0.12;

// Whether something thin lies over the root, such as a path over the ground.
fn is_covered(root: Root) -> bool {
    const LEAST_METRES = 0.04;
    return metres_hidden(root.position) > LEAST_METRES;
}

@compute @workgroup_size(64)
fn shade_swarm(
    @builtin(workgroup_id) group: vec3u,
    @builtin(local_invocation_index) local: u32,
) {
    let index = (group.x + group.y * 32768u) * 64u + local;
    if index >= swarm.count {
        return;
    }
    let stored = stored_roots[index];
    let seed = index + swarm.seed;
    let root = Root(
        stored.position + swarm.place,
        stored.normal,
        unpack4x8unorm(stored.colour).rgb,
        random(seed),
        random(seed ^ 0x5bd1e995u),
        index,
        frame.seconds,
    );
    let settings = load_settings(swarm.settings);
    let position = place(root, settings);
    let at = world_to_pixel(position);
    if !is_on_screen(at.xy) || metres_hidden(position) > ROOTED_METRES {
        return;
    }
    let result = glyph(Mote(root, position), settings);
    emit(result, at.xy, at.z, -frame.forward, swarm.size);
}
