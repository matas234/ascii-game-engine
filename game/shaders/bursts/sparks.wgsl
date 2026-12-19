// Sparks that cool from white to red. Each has its own short life.

fn place(particle: Particle, settings: Settings) -> vec3f {
    return thrown(particle, 9.8, 2.0);
}

fn glyph(mote: Mote, settings: Settings) -> Glyph {
    let cooled = mote.particle.share / mix(0.4, 1.0, mote.particle.seed);
    if cooled >= 1.0 {
        return no_glyph();
    }
    let colour = mix(vec3f(1.0, 0.85, 0.5), vec3f(0.9, 0.2, 0.02), cooled);
    var spark = glyph_of(pick("#*+'.", cooled), colour);
    spark.glow = settings.glow * (1.0 - cooled);
    spark.scale = mix(1.5, 0.3, cooled);
    return spark;
}
