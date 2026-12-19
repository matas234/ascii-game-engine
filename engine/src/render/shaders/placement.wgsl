// Where a part of the page, on which glyphs are made, shows up in the picture. As in
// `page.rs`.

struct Placement {
    // A point of the page.
    on_page: vec2f,
    // The same point in the picture.
    in_picture: vec2f,
    picture_size: vec2f,
    magnification: f32,
    padding: f32,
}

fn page_to_picture(placement: Placement, pixel: vec2f) -> vec2f {
    return placement.in_picture + (pixel - placement.on_page) * placement.magnification;
}

fn picture_to_page(placement: Placement, pixel: vec2f) -> vec2f {
    return placement.on_page + (pixel - placement.in_picture) / placement.magnification;
}

fn picture_to_clip(placement: Placement, pixel: vec2f) -> vec2f {
    return (pixel / placement.picture_size * 2.0 - 1.0) * vec2f(1.0, -1.0);
}
