// Everything moves one cell towards +x in each step.

fn step(at: vec2i, here: vec4f, settings: Settings) -> vec4f {
    return neighbour(at, vec2i(-1, 0)) * settings.kept;
}
