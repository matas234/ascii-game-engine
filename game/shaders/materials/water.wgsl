// Rows of waves that mirror what stands around and the sky above.

fn swell(ground: vec2f, seconds: f32) -> vec2f {
    let slow = noise(ground * 0.9 + vec2f(seconds * 0.35, seconds * 0.2)) - 0.5;
    let quick = noise(ground * 2.7 - vec2f(seconds * 0.5, 0.0)) - 0.5;
    return vec2f(slow + quick * 0.5, slow * 0.6 - quick * 0.5);
}

fn sky(direction: vec3f, settings: Settings) -> vec3f {
    let clouds = cloudy_noise(direction.xy * 4.0 + frame.seconds * 0.02);
    let moon = saturate(dot(direction, -frame.sun_direction));
    let halo = pow(moon, 60.0) * 2.5 + pow(moon, 8.0) * 0.25;
    return settings.sky * mix(0.35, 1.3, clouds) + frame.sun_colour * halo;
}

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    let ground = surface.position.xy;
    let waves = field_slope(settings.ripples, ground);
    let slope = waves * 1.6 + swell(ground, surface.seconds) * settings.swell;
    let normal = normalize(vec3f(-slope, 1.0));
    let mirrored = reflect(frame.forward, normal);
    let direction = normalize(vec3f(mirrored.xy, max(mirrored.z, 0.05)));
    let hit = trace(surface.position, direction, 12.0);
    var colour = mix(sky(direction, settings), hit.rgb * 0.8, saturate(hit.a * 4.0));
    colour += surface.colour * surface.light * 0.5;

    let height = field(settings.ripples, ground).x;
    let crest = saturate(length(waves) * 1.2 + abs(height) * 3.0);
    colour += vec3f(0.5, 0.7, 0.8) * crest * crest * (surface.light + 0.1);
    let bright = pow(saturate(luminance(colour) * 1.4 + crest * 0.3), 0.5);
    return glyph_of(pick(" .--~~=~≈", bright), colour * 1.5);
}
