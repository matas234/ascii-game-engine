// One glyph for each blade. Blades lean with the wind and away from feet.

fn gust(ground: vec2f) -> f32 {
    let moving = ground * 0.35 - vec2f(frame.seconds * 0.9, frame.seconds * 0.35);
    return cloudy_noise(moving) * 2.0 - 0.7;
}

fn lean(root: Root, settings: Settings) -> vec3f {
    let wind = gust(root.position.xy) * settings.wind;
    let flutter = sin(frame.seconds * 5.0 + root.seed * 40.0) * 0.06;
    let pushed = field(settings.trampling, root.position.xy).xy;
    let own = vec2f(root.seed, root.other_seed) - 0.5;
    let sideways = own * 0.7 + vec2f(0.9, 0.35) * (wind + flutter) + pushed * 2.5;
    return normalize(vec3f(sideways, 1.0));
}

fn place(root: Root, settings: Settings) -> vec3f {
    let height = settings.height * mix(0.35, 1.0, root.seed);
    return root.position + lean(root, settings) * height;
}

fn glyph(mote: Mote, settings: Settings) -> Glyph {
    let root = mote.root;
    let light = light_at(root.position + vec3f(0.0, 0.0, 0.15), vec3f(0.0, 0.0, 1.0));
    let patch_colour = cloudy_noise(root.position.xy * 0.5);
    let fresh = mix(root.colour * 0.6, settings.tip, root.seed * patch_colour);
    let shape = pick("||||'|;|", root.other_seed);
    var blade = glyph_of(shape, fresh * light * mix(0.7, 2.0, root.seed));
    blade.turn = turn_along(lean(root, settings));
    return blade;
}
