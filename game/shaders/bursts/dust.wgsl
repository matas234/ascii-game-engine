// Dust that the air stops soon. It grows while it fades.

fn place(particle: Particle, settings: Settings) -> vec3f {
    return thrown(particle, -0.5, 6.0);
}

fn glyph(mote: Mote, settings: Settings) -> Glyph {
    let particle = mote.particle;
    let light = light_at(mote.position, vec3f(0.0, 0.0, 1.0));
    let faded = 1.0 - particle.share;
    let colour = settings.colour * (light + 0.1) * faded * mix(0.6, 1.4, particle.seed);
    var puff = glyph_of(pick("%*:.", particle.share), colour);
    puff.scale = mix(0.7, 1.5, particle.share);
    return puff;
}
