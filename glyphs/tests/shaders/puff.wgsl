fn place(particle: Particle, settings: Settings) -> vec3f {
    return thrown(particle, 9.8, 0.0);
}

fn glyph(mote: Mote, settings: Settings) -> Glyph {
    return glyph_of('*', vec3f(1.0, 0.0, 0.0));
}
