// Puts line characters on silhouettes and folds. A steep edge gets one glyph where
// it crosses the middle of each text row of its object, and a flat edge one where
// it crosses the middle of each column. The other coordinate is exact, so lines
// join up and follow the edge off the grid.

const SAME_DEPTH_METRES = 0.25;
const SAME_NORMAL = 0.75;
const OUTLINE_CREASES = 2u;

struct EdgeSide {
    pixel: vec2i,
    object: u32,
    depth: f32,
    normal: vec3f,
    wants_creases: bool,
}

fn side_at(pixel: vec2i, id: u32) -> EdgeSide {
    let item = items[id - 1u];
    return EdgeSide(
        pixel,
        item.object,
        textureLoad(depth_texture, pixel, 0),
        normalize(textureLoad(normal_texture, pixel, 0).xyz),
        materials[item.material].outline == OUTLINE_CREASES,
    );
}

fn belongs(side: EdgeSide, pixel: vec2i) -> bool {
    let id = textureLoad(item_texture, pixel, 0).r;
    if id == 0u || items[id - 1u].object != side.object {
        return false;
    }
    let depth = textureLoad(depth_texture, pixel, 0);
    if abs(depth - side.depth) > SAME_DEPTH_METRES * metre * frame.depth_per_metre {
        return false;
    }
    if !side.wants_creases {
        return true;
    }
    let normal = normalize(textureLoad(normal_texture, pixel, 0).xyz);
    return dot(normal, side.normal) > SAME_NORMAL;
}

// From the edge into the object: the mean of the nearby pixels that belong to it.
fn inward(side: EdgeSide) -> vec2f {
    const REACH = 4;
    var total = vec2f(0.0);
    for (var y = -REACH; y <= REACH; y++) {
        for (var x = -REACH; x <= REACH; x++) {
            let step = vec2i(x, y);
            let at = clamp(side.pixel + step, vec2i(0), vec2i(frame.size) - 1);
            total += select(vec2f(0.0), vec2f(step), belongs(side, at));
        }
    }
    return total;
}

fn remainder(value: i32, size: i32) -> i32 {
    return ((value % size) + size) % size;
}

// The nearer of two pixels, which is the one whose outline shows.
fn owner(here: vec2i, beside: vec2i) -> vec2i {
    let depth = textureLoad(depth_texture, here, 0);
    let other = textureLoad(depth_texture, beside, 0);
    return select(here, beside, other < depth);
}

fn outline_glyph(side: EdgeSide, id: u32, edge: vec2f, is_steep_test: bool) {
    let into = inward(side);
    if dot(into, into) < 4.0 {
        return;
    }
    let along = normalize(vec2f(-into.y, into.x));
    let is_steep = abs(along.y) > abs(along.x) * 0.8;
    if is_steep != is_steep_test {
        return;
    }
    let item = items[id - 1u];
    let material = materials[item.material];
    let upright = along * select(1.0, -1.0, along.y > 0.0);
    let turn = atan2(-upright.x, -upright.y);
    var glyph = no_glyph();
    if is_steep {
        let leans = abs(turn) > 0.3;
        let slanted = select('\\', '/', turn < 0.0);
        glyph.character = select('|', slanted, leans);
    } else {
        glyph.character = '-';
    }
    let position = pixel_to_world(vec2f(side.pixel) + 0.5, side.depth);
    let colour = textureLoad(colour_texture, side.pixel, 0).rgb;
    var normal = side.normal;
    if is_portrait {
        normal = portrait_direction(normal);
    }
    glyph.colour = colour * light_at(position, normal) * 1.3;
    // Half a stroke inside, so the line belongs to the object.
    let inside = normalize(into) * 1.0;
    emit(glyph, edge + inside + item.nudge, side.depth, side.normal, material.size);
}

fn try_edge(here: vec2i, beside: vec2i, is_steep_test: bool) {
    let pixel = owner(here, beside);
    let id = textureLoad(item_texture, pixel, 0).r;
    if id == 0u {
        return;
    }
    let item = items[id - 1u];
    begin_item(item);
    let material = materials[item.material];
    if material.outline == 0u {
        return;
    }
    let cell = vec2i(material.cell);
    let from_origin = here - item.grid_origin;
    let off_row = remainder(from_origin.y, cell.y) != cell.y / 2;
    let off_column = remainder(from_origin.x, cell.x) != cell.x / 2;
    if select(off_column, off_row, is_steep_test) {
        return;
    }
    let side = side_at(pixel, id);
    let other = select(here, beside, all(pixel == here));
    if belongs(side, other) {
        return;
    }
    let middle = (vec2f(here) + vec2f(beside) + 1.0) / 2.0;
    outline_glyph(side, id, middle, is_steep_test);
}

@compute @workgroup_size(8, 8)
fn find_outlines(@builtin(global_invocation_id) at: vec3u) {
    if any(at.xy + 1u >= frame.size) {
        return;
    }
    let pixel = vec2i(at.xy);
    try_edge(pixel, pixel + vec2i(1, 0), true);
    try_edge(pixel, pixel + vec2i(0, 1), false);
}
