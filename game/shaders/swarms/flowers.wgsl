// Small blossoms over the grass: '*', 'o' and now and then "o*o". Three roots in a row
// stand in one place and make up one flower.

const BLOSSOMS = 3u;

fn flower_seed(root: Root) -> f32 {
    return random((root.index / BLOSSOMS) ^ 0x9e3779b9u);
}

fn is_wide(root: Root, settings: Settings) -> bool {
    return flower_seed(root) < settings.wide;
}

fn place(root: Root, settings: Settings) -> vec3f {
    const STEP_PIXELS = 9.0;
    let sway = field(settings.sway, root.position.xy).xy
        + field(settings.trampling, root.position.xy).xy * 2.5;
    let head = root.position + normalize(vec3f(sway, 1.0)) * settings.height;
    let aside = f32(root.index % BLOSSOMS) - 1.0;
    let pixels = frame.right * aside * STEP_PIXELS - frame.up * abs(aside) * 3.0;
    return head + pixels / max(frame.pixels_per_metre, settings.sparse_zoom);
}

fn glyph(mote: Mote, settings: Settings) -> Glyph {
    let root = mote.root;
    let is_middle = root.index % BLOSSOMS == 1u;
    let wide = is_wide(root, settings);
    if (!is_middle && !wide) || is_covered(root) {
        return no_glyph();
    }
    let is_star = is_middle && (wide || flower_seed(root) < 0.65);
    let light = light_at(mote.position, vec3f(0.0, 0.0, 1.0));
    var blossom = glyph_of(select('o', '*', is_star), settings.colour * light);
    blossom.solid = true;
    return blossom;
}
