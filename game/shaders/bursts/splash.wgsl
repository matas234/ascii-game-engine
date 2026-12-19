// Drops that get smaller on their way.

fn place(particle: Particle, settings: Settings) -> vec3f {
    return thrown(particle, 9.8, 0.5);
}

fn glyph(mote: Mote, settings: Settings) -> Glyph {
    if mote.position.z < settings.level {
        return no_glyph();
    }
    let particle = mote.particle;
    let light = light_at(mote.position, vec3f(0.0, 0.0, 1.0));
    let colour = settings.colour * (light + 0.25) * mix(0.6, 1.6, particle.seed);
    var drop = glyph_of(pick("o*:'.", particle.share), colour);
    drop.scale = mix(1.4, 0.4, particle.share);
    return drop;
}
