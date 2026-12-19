// Finds the pixels where a glyph belongs and sorts them by material kind.

@group(2) @binding(3) var<storage, read_write> dispatches: array<vec4u>;

fn item_at(pixel: vec2i) -> u32 {
    return textureLoad(item_texture, pixel, 0).r;
}

fn add_anchor(pixel: vec2i, offset: vec2f, seed: u32, fade: f32, turn: f32, kind: u32) {
    let index = atomicAdd(&tally.anchors, 1u);
    if index >= frame.anchor_capacity {
        return;
    }
    anchors[index] = Anchor(
        u32(pixel.x) | (u32(pixel.y) << 16u),
        pack2x16float(offset),
        seed,
        pack2x16float(vec2f(fade, turn)),
    );
    atomicAdd(&tally.kinds[kind], 1u);
}

// Whether the object ends here and something lies behind it. An outline is drawn
// there instead.
fn is_at_silhouette(pixel: vec2i, object: u32, reach: vec2i) -> bool {
    let depth = textureLoad(depth_texture, pixel, 0);
    let steps = array<vec2i, 4>(
        vec2i(reach.x, 0), vec2i(-reach.x, 0), vec2i(0, reach.y), vec2i(0, -reach.y),
    );
    for (var i = 0; i < 4; i++) {
        let beside = clamp(pixel + steps[i], vec2i(0), vec2i(frame.size) - 1);
        let other = item_at(beside);
        let is_other = other == 0u || items[other - 1u].object != object;
        if is_other && textureLoad(depth_texture, beside, 0) > depth {
            return true;
        }
    }
    return false;
}

fn grid_anchor(pixel: vec2i, item: Item, material: MaterialRecord) {
    let cell = vec2i(material.cell);
    let from_origin = pixel - item.grid_origin;
    let inside = ((from_origin % cell) + cell) % cell;
    if any(inside != cell / 2) {
        return;
    }
    let outlined = material.outline != 0u;
    if outlined && is_at_silhouette(pixel, item.object, cell / 2) {
        return;
    }
    let column_row = (from_origin - inside) / cell;
    let seed = scramble(
        bitcast<u32>(column_row.x) + scramble(bitcast<u32>(column_row.y) + item.object),
    );
    add_anchor(pixel, vec2f(0.0), seed, 1.0, 0.0, material.kind);
}

// How uv changes from this pixel to the next one along `step`.
fn uv_change(pixel: vec2i, step: vec2i, id: u32, uv: vec2f) -> vec2f {
    let after = pixel + step;
    let before = pixel - step;
    var change = vec2f(1e6);
    if all(after < vec2i(frame.size)) && item_at(after) == id {
        change = textureLoad(uv_texture, after, 0).xy - uv;
    }
    if all(before >= vec2i(0)) && item_at(before) == id {
        let other = uv - textureLoad(uv_texture, before, 0).xy;
        // The smaller one does not cross a seam in the uv.
        change = select(change, other, dot(other, other) < dot(change, change));
    }
    return change;
}

// Pixels a glyph takes up along a direction on screen.
fn extent(direction: vec2f, cell: vec2f) -> f32 {
    let along = abs(normalize(direction));
    return min(cell.x / max(along.x, 1e-4), cell.y / max(along.y, 1e-4));
}

// The lattice sits at whole multiples of a power of two in uv, so it rides on the
// surface. When the surface shrinks on screen the power goes up, and the points
// about to vanish have faded by then.
fn surface_anchor(pixel: vec2i, id: u32, item: Item, material: MaterialRecord) {
    let uv = textureLoad(uv_texture, pixel, 0).xy;
    let along_x = uv_change(pixel, vec2i(1, 0), id, uv);
    let along_y = uv_change(pixel, vec2i(0, 1), id, uv);
    let determinant = along_x.x * along_y.y - along_x.y * along_y.x;
    if abs(determinant) < 1e-12 || abs(determinant) > 1.0 {
        return;
    }
    // Pixels moved for one unit of u and of v: the inverse of the change in uv.
    let for_u = vec2f(along_y.y, -along_x.y) / determinant;
    let for_v = vec2f(-along_y.x, along_x.x) / determinant;
    let cell = vec2f(material.cell);
    let needed = vec2f(
        extent(for_u, cell) / length(for_u),
        extent(for_v, cell) / length(for_v),
    );
    let spacing = exp2(ceil(log2(needed)));
    let nearest = round(uv / spacing);
    let away = nearest * spacing - uv;
    let offset = for_u * away.x + for_v * away.y;
    // Exactly one pixel has the lattice point within half a pixel of its middle.
    if any(offset < vec2f(-0.5)) || any(offset >= vec2f(0.5)) {
        return;
    }
    let room = spacing / needed;
    let is_odd = (vec2i(nearest) & vec2i(1)) == vec2i(1);
    let fades = select(vec2f(1.0), smoothstep(vec2f(1.0), vec2f(1.4), room), is_odd);
    let place = vec2i(round(nearest * spacing * 1024.0));
    let seed = scramble(
        bitcast<u32>(place.x) + scramble(bitcast<u32>(place.y) + item.object),
    );
    let turn = atan2(-for_v.y, for_v.x);
    add_anchor(pixel, offset + 0.5, seed, fades.x * fades.y, turn, material.kind);
}

@compute @workgroup_size(8, 8)
fn find_anchors(@builtin(global_invocation_id) at: vec3u) {
    if any(at.xy >= frame.size) {
        return;
    }
    let pixel = vec2i(at.xy);
    let id = item_at(pixel);
    if id == 0u {
        return;
    }
    let item = items[id - 1u];
    let material = materials[item.material];
    switch material.glyph_layout {
        case LAYOUT_GRID: {
            grid_anchor(pixel, item, material);
        }
        case LAYOUT_SURFACE: {
            surface_anchor(pixel, id, item, material);
        }
        default: {}
    }
}

const GROUP = 64u;

@compute @workgroup_size(1)
fn plan_kinds() {
    var start = 0u;
    for (var kind = 0u; kind < KINDS; kind++) {
        let count = atomicLoad(&tally.kinds[kind]);
        tally.starts[kind] = start;
        dispatches[kind] = vec4u((count + GROUP - 1u) / GROUP, 1u, 1u, 0u);
        start += count;
    }
    dispatches[KINDS] = vec4u((start + GROUP - 1u) / GROUP, 1u, 1u, 0u);
}

@compute @workgroup_size(64)
fn sort_anchors(@builtin(global_invocation_id) at: vec3u) {
    let count = min(atomicLoad(&tally.anchors), frame.anchor_capacity);
    if at.x >= count {
        return;
    }
    let packed = anchors[at.x].pixel;
    let pixel = vec2i(vec2u(packed & 0xffffu, packed >> 16u));
    let kind = materials[items[item_at(pixel) - 1u].material].kind;
    let place = tally.starts[kind] + atomicAdd(&tally.taken[kind], 1u);
    sorted[place] = at.x;
}

struct DrawArguments {
    index_count: u32,
    instance_count: u32,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
}

// As in `text_pass.rs`.
const GLYPHS_IN_BATCH = 4096u;

@group(2) @binding(4) var<storage, read_write> text_draws: array<DrawArguments, 4>;

@compute @workgroup_size(1)
fn finish_glyphs() {
    write_draws(0u, 0u, min(atomicLoad(&tally.glyphs), frame.glyph_capacity));
    let portraits = min(atomicLoad(&tally.portrait_glyphs), PORTRAIT_CAPACITY);
    write_draws(2u, frame.glyph_capacity, portraits);
}

// Whole batches, then the glyphs that are left.
fn write_draws(number: u32, first: u32, count: u32) {
    let batches = count / GLYPHS_IN_BATCH;
    let drawn = batches * GLYPHS_IN_BATCH;
    let corner = i32(first * 4u);
    text_draws[number] =
        DrawArguments(GLYPHS_IN_BATCH * 6u, batches, 0u, corner, 0u);
    text_draws[number + 1u] =
        DrawArguments((count - drawn) * 6u, 1u, 0u, corner + i32(drawn * 4u), 0u);
}
