fn place(root: Root, settings: Settings) -> vec3f {
    let time = frame.seconds + root.seed * 30.0;
    return root.position + vec3f(sin(time), cos(time), sin(time * 0.7)) * 0.3;
}

fn glyph(mote: Mote, settings: Settings) -> Glyph {
    let hue = mote.root.position.xyz * 0.4 + vec3f(0.0, 2.1, 4.2);
    var result = glyph_of(pick("/|-+*x", mote.root.seed), 0.3 + 0.3 * cos(hue));
    result.turn = mote.root.other_seed * 6.28 + frame.seconds;
    return result;
}
