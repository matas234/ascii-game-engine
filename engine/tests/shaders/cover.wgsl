fn place(root: Root, settings: Settings) -> vec3f {
    return root.position - frame.forward * 0.3;
}

fn glyph(mote: Mote, settings: Settings) -> Glyph {
    var cover = glyph_of('*', vec3f(0.0, 1.0, 0.0));
    cover.solid = settings.solid != 0u;
    return cover;
}
