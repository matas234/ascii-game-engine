// Grass pushed aside. xy is the way it lies, and it slowly stands up again.

fn step(at: vec2i, here: vec4f, settings: Settings) -> vec4f {
    return here * settings.memory;
}
