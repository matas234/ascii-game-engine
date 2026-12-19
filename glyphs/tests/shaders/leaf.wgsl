fn place(root: Root, settings: Settings) -> vec3f {
    return root.position + vec3f(wind_at(root.position.xy), 0.0) * settings.give;
}

fn glyph(mote: Mote, settings: Settings) -> Glyph {
    return glyph_of('#', vec3f(1.0));
}
