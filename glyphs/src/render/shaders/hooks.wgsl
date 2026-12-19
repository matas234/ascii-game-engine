// What a material's optional functions work on.

// Runs once for each vertex, in the world, before it reaches the screen.
struct Vertex {
    position: vec3f,
    normal: vec3f,
    uv: vec2f,
}

// Runs once for each pixel of the hidden render.
struct Pixel {
    position: vec3f,
    normal: vec3f,
    uv: vec2f,
    colour: vec3f,
}
