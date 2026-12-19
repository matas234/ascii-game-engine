fn place(root: Root, settings: Settings) -> vec3f {
    return root.position;
}

fn glyph(mote: Mote, settings: Settings) -> Glyph {
    var block = glyph_of('#', vec3f(1.0, 0.0, 0.0));
    block.scale = settings.scale;
    return block;
}
