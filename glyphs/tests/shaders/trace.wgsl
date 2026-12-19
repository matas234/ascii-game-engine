// Lit where its field is.

fn glyph(surface: Surface, settings: Settings) -> Glyph {
    let is_marked = field(settings.field, surface.position.xy).x > 0.5;
    return glyph_of(select(' ', '#', is_marked), vec3f(1.0));
}
