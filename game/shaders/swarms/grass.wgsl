// One stroke for each blade. Neighbours are combed the same way, then lean with the wind
// and away from feet.

fn comb(ground: vec2f) -> vec2f {
    let strands = ground * 0.55;
    return (vec2f(noise(strands), noise(strands + 57.0)) - 0.5) * 1.1;
}

fn lean(root: Root, settings: Settings) -> vec3f {
    let ground = root.position.xy;
    let own = (vec2f(root.seed, root.other_seed) - 0.5) * 0.9;
    let sway = field(settings.sway, ground).xy * mix(0.7, 1.3, root.seed);
    let flutter = sin(frame.seconds * mix(7.0, 13.0, root.other_seed) + root.seed * 40.0);
    let pushed = field(settings.trampling, ground).xy * 2.5;
    let sideways = comb(ground) + own + sway * (1.0 + flutter * 0.15) + pushed;
    return normalize(vec3f(sideways, 1.0));
}

// Glyphs keep their size when the camera comes closer, so more blades have to fill the
// room between them. New ones grow in. 0 for a blade that is not needed yet.
fn growth(root: Root, settings: Settings) -> f32 {
    let closeness = max(frame.pixels_per_metre, settings.sparse_zoom) / settings.full_zoom;
    let needed = closeness * closeness;
    return saturate((needed - random(root.index ^ 0x2545f491u)) / (needed * 0.15));
}

// A stroke stands on its root, so its middle is half its length up the blade.
fn place(root: Root, settings: Settings) -> vec3f {
    const STROKE_PIXELS = 15.0;
    let length = min(settings.height, STROKE_PIXELS / frame.pixels_per_metre);
    return root.position + lean(root, settings) * length * 0.5;
}

fn glyph(mote: Mote, settings: Settings) -> Glyph {
    let root = mote.root;
    let grown = growth(root, settings);
    if grown <= 0.0 || is_covered(root) {
        return no_glyph();
    }
    let ground = root.position.xy;
    let light = light_at(root.position + vec3f(0.0, 0.0, 0.15), vec3f(0.0, 0.0, 1.0));
    let fresh = smoothstep(0.35, 0.65, cloudy_noise(ground * 0.6) * 0.6 + root.seed * 0.4);
    let tuft = mix(0.2, 0.85, smoothstep(0.25, 0.75, noise(ground * 1.3 + 11.0)));
    let shade = tuft * mix(0.3, 1.2, root.other_seed);
    let colour = mix(settings.faded, settings.fresh, fresh);
    var blade = glyph_of('|', colour * light * shade);
    blade.turn = turn_along(lean(root, settings));
    blade.scale = grown * mix(0.8, 1.45, root.seed);
    blade.solid = true;
    return blade;
}
