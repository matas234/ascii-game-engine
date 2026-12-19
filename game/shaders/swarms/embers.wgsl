// Sparks that rise from a fire, cool, shrink and vanish.

fn age(root: Root) -> f32 {
    return fract(frame.seconds * mix(0.3, 0.7, root.seed) + root.other_seed);
}

fn place(root: Root, settings: Settings) -> vec3f {
    let share = age(root);
    let sway = sin(frame.seconds * 3.0 + root.seed * 30.0) * 0.25 * share;
    return root.position + vec3f(sway, sway * 0.6, settings.height * share);
}

fn glyph(mote: Mote, settings: Settings) -> Glyph {
    let cooled = age(mote.root);
    let colour = mix(vec3f(1.0, 0.6, 0.2), vec3f(0.5, 0.05, 0.0), cooled);
    var ember = glyph_of(pick("*+:'.", cooled), colour * (1.0 - cooled));
    ember.glow = 1.0 - cooled;
    ember.scale = mix(1.4, 0.4, cooled);
    return ember;
}
