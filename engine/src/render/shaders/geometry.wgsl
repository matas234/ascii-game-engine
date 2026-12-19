// The hidden 3D render. A material may define `displace` and `paint`.

struct VertexInput {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) colour: vec4f,
    @location(4) joints: vec4u,
    @location(5) weights: vec4f,
    @builtin(instance_index) item: u32,
}

struct Varyings {
    @builtin(position) clip: vec4f,
    // Local, as are all vertices here until a material sees them.
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) colour: vec3f,
    @location(4) @interpolate(flat) item: u32,
}

struct Targets {
    @location(0) item: u32,
    @location(1) colour: vec4f,
    @location(2) normal: vec4f,
    @location(3) uv: vec2f,
}

fn skinned(input: VertexInput, first_joint: u32) -> Vertex {
    if first_joint == NO_JOINTS || all(input.weights == vec4f(0.0)) {
        return Vertex(input.position, input.normal, input.uv);
    }
    var position = vec3f(0.0);
    var normal = vec3f(0.0);
    for (var i = 0u; i < 4u; i++) {
        let rows = joints[first_joint + input.joints[i]].rows;
        position += transform_point(rows, input.position) * input.weights[i];
        normal += transform_direction(rows, input.normal) * input.weights[i];
    }
    return Vertex(position, normal, input.uv);
}

fn placed_vertex(input: VertexInput) -> Vertex {
    let item = items[input.item];
    var vertex = skinned(input, item.first_joint);
    vertex.position = transform_point(item.rows, vertex.position);
    vertex.normal = normalize(transform_direction(item.rows, vertex.normal));
    let settings = materials[item.material].settings;
    if item.portrait_metre == 0.0 {
        return displaced_in_world(vertex, settings);
    }
    return displaced_in_portrait(vertex, item, settings);
}

// Adds only the difference, so that what a material leaves alone is not rounded.
fn displaced_in_world(vertex: Vertex, settings: u32) -> Vertex {
    let place = vertex.position + frame.origin;
    var moved = displaced(Vertex(place, vertex.normal, vertex.uv), settings);
    moved.position = vertex.position + (moved.position - place);
    return moved;
}

// As far as it would move in the world, for the size that the portrait has.
fn displaced_in_portrait(vertex: Vertex, item: Item, settings: u32) -> Vertex {
    let origin = vec3f(item.rows[0].w, item.rows[1].w, item.rows[2].w);
    let place = (vertex.position - origin) / item.portrait_metre;
    var moved = displaced(Vertex(place, vertex.normal, vertex.uv), settings);
    moved.position = moved.position * item.portrait_metre + origin;
    return moved;
}

@vertex
fn vertex_main(input: VertexInput) -> Varyings {
    let vertex = placed_vertex(input);
    var out: Varyings;
    out.clip = frame.view_projection * vec4f(vertex.position, 1.0);
    out.position = vertex.position;
    out.normal = vertex.normal;
    out.uv = vertex.uv;
    out.colour = input.colour.rgb;
    out.item = input.item;
    return out;
}

@vertex
fn shadow_vertex_main(input: VertexInput) -> @builtin(position) vec4f {
    return frame.shadow_projection * vec4f(placed_vertex(input).position, 1.0);
}

// A texture's colour, averaged over about half a glyph. Finer detail would only make
// glyphs flicker. Images count v from the top.
fn texture_colour(uv: vec2f, item: Item) -> vec3f {
    let blur = log2(f32(materials[item.material].cell.x) * 0.5);
    let at = vec2f(uv.x, 1.0 - uv.y);
    let is_flat = item.texture >= FLAT_COLOUR;
    let layer = select(item.texture, 0u, is_flat);
    let sampled = textureSampleBias(textures, repeat_sampler, at, layer, blur).rgb;
    let flat_colour = pow(unpack4x8unorm(item.texture).rgb, vec3f(2.2));
    return select(sampled, flat_colour, is_flat);
}

fn surface_targets(in: Varyings) -> Targets {
    let item = items[in.item];
    // Thin sheets show their back, so the normal turns to face the camera.
    let towards = select(
        normalize(frame.eye - in.position),
        -frame.forward,
        frame.orthographic == 1u,
    );
    var normal = normalize(in.normal);
    normal = select(normal, -normal, dot(normal, towards) < 0.0);
    let position = in.position + frame.origin;
    let pixel = painted(
        Pixel(position, normal, in.uv, in.colour * texture_colour(in.uv, item)),
        materials[item.material].settings,
    );
    return Targets(
        in.item + 1u,
        vec4f(pixel.colour, 1.0),
        vec4f(pixel.normal, 0.0),
        pixel.uv,
    );
}

@fragment
fn fragment_main(in: Varyings) -> Targets {
    return surface_targets(in);
}

// Draws the world's image in a mirror, leaving out what is behind the glass.
@fragment
fn mirrored_fragment_main(in: Varyings) -> Targets {
    let plane = frame.mirror_planes[items[in.item].mirror - 1u];
    if dot(plane, vec4f(in.position, 1.0)) > -0.005 {
        discard;
    }
    return surface_targets(in);
}

// Empties the depth inside a mirror so its image can be drawn there.
@fragment
fn clear_depth_main() -> @builtin(frag_depth) f32 {
    return 1.0;
}
