// Rows of waves that mirror what stands around and the sky above.

fn swell(ground: vec2f, seconds: f32) -> vec2f {
    let slow = noise(ground * 0.9 + vec2f(seconds * 0.35, seconds * 0.2)) - 0.5;
    let quick = noise(ground * 2.7 - vec2f(seconds * 0.5, 0.0)) - 0.5;
    return vec2f(slow + quick * 0.5, slow * 0.6 - quick * 0.5);
}

// Clouds and a moon. The camera's rays run side by side, so the same bit of sky would
// show everywhere; spreading them out from the middle of the water fits more in.
fn sky(ground: vec2f, direction: vec3f, settings: Settings) -> vec3f {
    let level = frame.forward.xy;
    let seen = (ground - settings.middle) * 0.16 + (direction.xy - level) * 1.4;
    let clouds = cloudy_noise(seen * 2.2 + vec2f(frame.seconds * 0.02, 0.0));
    let from_moon = length(seen - settings.moon);
    let disc = smoothstep(0.17, 0.13, from_moon) * 1.6;
    let haze = exp(-from_moon * 3.5) * 0.35;
    let lit = smoothstep(0.35, 0.75, clouds);
    return settings.sky * mix(0.4, 2.2, lit) + frame.sun_colour * (disc + haze * lit);
}

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    let ground = surface.position.xy;
    let waves = field_slope(settings.ripples, ground);
    let slope = waves * 1.6 + swell(ground, surface.seconds) * settings.swell;
    let normal = normalize(vec3f(-slope, 1.0));
    let mirrored = reflect(frame.forward, normal);
    let direction = normalize(vec3f(mirrored.xy, max(mirrored.z, 0.05)));
    let hit = trace(surface.position, direction, 12.0);
    var colour = mix(sky(ground, direction, settings), hit.rgb * 0.8, saturate(hit.a * 4.0));
    colour += surface.colour * surface.light * 0.5;

    let height = field(settings.ripples, ground).x;
    let crest = clamp(height * settings.crests, -1.0, 1.0);
    colour *= 1.0 + crest * 0.6;
    colour += settings.foam * max(crest, 0.0) * (surface.light + 0.15);
    // Short dashes that drift sideways, each row at its own pace.
    let row = floor(surface.position.x * 3.1 - surface.position.y * 3.1);
    let drift = noise(vec2f(dot(ground, vec2f(1.1, 0.9)) + surface.seconds * 0.3, row));
    let bright = pow(saturate(luminance(colour) * 1.3), 0.5);
    let shape = pick(" .--~~==≈", bright * mix(0.55, 1.25, drift) + crest * 0.35);
    return glyph_of(shape, colour * 1.6);
}
