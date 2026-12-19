fn place(root: Root, settings: Settings) -> vec3f {
    return root.position;
}

fn glyph(mote: Mote, settings: Settings) -> Glyph {
    return glyph_of('*', settings.colour);
}
