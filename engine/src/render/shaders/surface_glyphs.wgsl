// Runs a material's `glyph` function for every anchor of its kind.

struct Surface {
    // In the world, in metres.
    position: vec3f,
    normal: vec3f,
    uv: vec2f,
    // How uv changes from this cell to the next one right and down.
    uv_right: vec2f,
    uv_down: vec2f,
    // Base colour, linear RGB.
    colour: vec3f,
    // Light arriving from everywhere, linear RGB.
    light: vec3f,
    // How bright that light is, 0 in the dark and about 1 in full light.
    brightness: f32,
    // A random number from 0 to 1 that stays with this glyph.
    seed: f32,
    // Another one.
    other_seed: f32,
    // The turn of the uv's v axis on screen, for strokes that follow the surface.
    turn: f32,
    seconds: f32,
    // From 0 where the surface is seen edge on to 1 where it faces the camera.
    facing: f32,
    // The cell in pixels.
    cell: vec2f,
}

fn lit(character: u32, surface: Surface) -> Glyph {
    return glyph_of(character, surface.colour * surface.light);
}

// A character from a ramp of light to dense ones. The character carries how bright
// the surface is, so its colour is lifted and mostly carries the hue.
fn shaded(ramp: Ramp, surface: Surface) -> Glyph {
    let seen = surface.colour * surface.light;
    let peak = max(max(seen.r, seen.g), max(seen.b, 1e-4));
    return glyph_of(pick(ramp, tone(surface)), seen * pow(peak, -0.4));
}

// How bright the surface looks, 0 to 1, in even steps for the eye.
fn tone(surface: Surface) -> f32 {
    return pow(saturate(luminance(surface.colour * surface.light)), 0.45);
}

// Whether the line where a value is zero runs through this cell. The line comes out
// one glyph thick. `right` and `down` are how the value changes over a cell.
fn is_on_line(value: f32, right: f32, down: f32) -> bool {
    return abs(value) <= 0.5 * max(abs(right), abs(down));
}

// The character that runs along that line. Where the line is close to level, the
// character also shows how high in the cell it runs, so it climbs in small steps.
fn line_character(value: f32, right: f32, down: f32, surface: Surface) -> u32 {
    let steepness = abs(right / surface.cell.x) / max(abs(down / surface.cell.y), 1e-6);
    if steepness > 3.0 {
        return '|';
    }
    if steepness < 1.0 {
        return pick("¯-_", 0.5 - value / down);
    }
    return select('/', '\\', right * down < 0.0);
}

// Averages base colour over the cell, so thin stripes do not flicker.
fn cell_colour(pixel: vec2i, id: u32, cell: vec2i) -> vec3f {
    var total = textureLoad(colour_texture, pixel, 0).rgb;
    var count = 1.0;
    for (var i = 0; i < 4; i++) {
        let corner = vec2i(i & 1, i >> 1) * 2 - 1;
        let beside = pixel + corner * cell / 4;
        if textureLoad(item_texture, beside, 0).r == id {
            total += textureLoad(colour_texture, beside, 0).rgb;
            count += 1.0;
        }
    }
    return total / count;
}

fn uv_step(pixel: vec2i, step: vec2i, id: u32, uv: vec2f) -> vec2f {
    let ahead = textureLoad(item_texture, pixel + step, 0).r == id;
    let beside = select(pixel - step, pixel + step, ahead);
    let change = textureLoad(uv_texture, beside, 0).xy - uv;
    return select(-change, change, ahead);
}

struct Place {
    position: vec3f,
    normal: vec3f,
}

// A mirror's image is lit like the real thing, on this side of the glass.
fn unmirrored(place: Place, mirror: u32) -> Place {
    if mirror == 0u {
        return place;
    }
    let plane = frame.mirror_planes[mirror - 1u];
    let height = dot(plane, vec4f(place.position - frame.origin, 1.0));
    return Place(
        place.position - 2.0 * height * plane.xyz,
        reflect(place.normal, plane.xyz),
    );
}

// Counted from the portrait's top left corner, in its own metres and axes.
fn in_portrait(place: Place, item: Item) -> Place {
    const MIDDLE_DEPTH = 0.5;
    let corner = pixel_to_world(vec2f(item.grid_origin), MIDDLE_DEPTH);
    return Place(
        portrait_direction(place.position - corner) / metre,
        portrait_direction(place.normal),
    );
}

@compute @workgroup_size(64)
fn shade_anchors(@builtin(global_invocation_id) at: vec3u) {
    if at.x >= atomicLoad(&tally.kinds[KIND]) {
        return;
    }
    let anchor = anchors[sorted[tally.starts[KIND] + at.x]];
    let pixel = vec2i(vec2u(anchor.pixel & 0xffffu, anchor.pixel >> 16u));
    let id = textureLoad(item_texture, pixel, 0).r;
    let item = items[id - 1u];
    begin_item(item);
    let material = materials[item.material];
    let depth = textureLoad(depth_texture, pixel, 0);
    let normal = normalize(textureLoad(normal_texture, pixel, 0).xyz);
    let seen = Place(pixel_to_world(vec2f(pixel) + 0.5, depth), normal);
    var real = unmirrored(seen, item.mirror);
    if is_portrait {
        real = in_portrait(seen, item);
    }
    let fade_and_turn = unpack2x16float(anchor.fade_and_turn);

    var surface: Surface;
    surface.position = real.position;
    surface.normal = real.normal;
    surface.uv = textureLoad(uv_texture, pixel, 0).xy;
    surface.cell = vec2f(material.cell);
    surface.uv_right = uv_step(pixel, vec2i(1, 0), id, surface.uv) * surface.cell.x;
    surface.uv_down = uv_step(pixel, vec2i(0, 1), id, surface.uv) * surface.cell.y;
    surface.colour = cell_colour(pixel, id, vec2i(material.cell));
    surface.light = light_at(real.position, real.normal)
        * mix(0.35, 1.0, openness(seen.position, seen.normal, anchor.seed));
    surface.brightness = luminance(surface.light);
    surface.seed = random(anchor.seed);
    surface.other_seed = random(anchor.seed + 1u);
    surface.turn = fade_and_turn.y - 1.5707963;
    surface.seconds = frame.seconds;
    surface.facing = saturate(-dot(normal, frame.forward));

    var result = glyph(surface, load_settings(material.settings));
    result.colour *= fade_and_turn.x;
    let position = vec2f(pixel) + unpack2x16float(anchor.offset) + item.nudge;
    emit(result, position, depth, normal, material.size);
}
