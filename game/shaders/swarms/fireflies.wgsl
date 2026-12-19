// Sparks that wander around their root and blink.

fn place(root: Root, settings: Settings) -> vec3f {
    let time = frame.seconds * 0.4 + root.seed * 50.0;
    let drift = vec3f(
        sin(time) + sin(time * 2.3 + root.other_seed * 9.0) * 0.5,
        cos(time * 0.9) + sin(time * 1.7) * 0.5,
        sin(time * 1.3) * 0.5,
    );
    return root.position + drift * settings.roam;
}

fn glyph(mote: Mote, settings: Settings) -> Glyph {
    let phase = frame.seconds * 1.5 + mote.root.seed * 40.0;
    let blink = pow(saturate(sin(phase)), 2.0);
    var spark = glyph_of(pick("..:o*", blink), settings.colour * blink);
    spark.glow = blink * 1.5;
    return spark;
}
