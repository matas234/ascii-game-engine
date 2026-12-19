// Waves on water. x is the height and y how fast it changes.

fn step(at: vec2i, here: vec4f, settings: Settings) -> vec4f {
    let beside = neighbour(at, vec2i(1, 0)).x + neighbour(at, vec2i(-1, 0)).x
        + neighbour(at, vec2i(0, 1)).x + neighbour(at, vec2i(0, -1)).x;
    let pull = beside * 0.25 - here.x;
    let speed = (here.y + pull * settings.stiffness) * settings.damping;
    return vec4f((here.x + speed) * 0.9995, speed, 0.0, 0.0);
}
