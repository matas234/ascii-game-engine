// Waves on water. x is the height and y how fast it changes.

fn step(at: vec2i, here: vec4f, settings: Settings) -> vec4f {
    let beside = neighbour(at, vec2i(1, 0)).x + neighbour(at, vec2i(-1, 0)).x
        + neighbour(at, vec2i(0, 1)).x + neighbour(at, vec2i(0, -1)).x;
    // A footstep only pushes down, so without a pull to level its hollow would stay.
    let pull = (beside * 0.25 - here.x) * settings.stiffness - here.x * settings.level;
    let speed = (here.y + pull) * settings.damping;
    return vec4f(here.x + speed, speed, 0.0, 0.0);
}
