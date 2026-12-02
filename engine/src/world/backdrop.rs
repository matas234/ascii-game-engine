use crate::{ConvertOptions, Glyph, Matching, colour::linear_to_srgb, convert_image};
use glam::{Quat, Vec2, Vec3};
use image::{Rgba, RgbaImage};

use crate::world::area::{Buckets, ScreenArea};
use crate::world::material::Sample;
use crate::world::model::Vertex;
use crate::world::occlusion::{ViewAxes, barycentric};
use crate::world::paint::Paint;
use crate::world::shading::light_at;

// Image pixels per cell, across and down. More gives the converter finer
// shapes to match, and costs more to convert.
const PIXELS_ACROSS: u32 = 6;
const PIXELS_DOWN: u32 = 10;
// Letters and digits match brick corners and stones too well, and `$`, `&`
// and `@` read as noise in grass, so the grid draws with the other symbols.
const SYMBOLS: &str = r##"!"#%'()*+,-./:;<=>?[\]^_`{|}~"##;
// Cells per glyph the edge and detail passes may add.
const CELLS_PER_EDGE: u32 = 25;
const CELLS_PER_DETAIL: u32 = 80;
// The converter's share of darkness kept in the colour: the rest shows only
// in the character.
const BRIGHTEN: f32 = 0.85;
// Edge and detail glyphs sit this far in front of the base per layer, so
// they draw over it.
// The side of the squares the glyphs are sorted into, in world units.
const BUCKET_SIZE: f32 = 8.0;
const LAYER_LIFT: f32 = 0.02;

/// A still surface of the world and the paint for it, in world space.
pub struct Surface<'a> {
    pub triangles: &'a [[Vertex; 3]],
    pub paint: &'a dyn Paint,
    /// The surface's own colour, which the paint sees in its samples.
    pub colour: Vec3,
}

/// Still surfaces drawn as glyphs on a grid of cells fixed to the world, so
/// they stay in place as the camera slides. The surfaces are painted into a
/// fine image, and the image converter picks the base glyph of each cell,
/// then adds edge and detail glyphs off the grid, as it does for pictures.
pub struct Backdrop {
    glyphs: Buckets<Glyph>,
}

/// Which surface is nearest the camera at one pixel, and where on it.
#[derive(Clone, Copy)]
struct Hit {
    depth: f32,
    surface: usize,
    triangle: usize,
    weights: Vec3,
}

/// The pixels of the cells that cover the surfaces, in screen-plane units.
struct Lattice {
    /// The bottom-left corner, on a cell boundary.
    corner: Vec2,
    columns: u32,
    rows: u32,
    pixel: Vec2,
}

impl Lattice {
    /// The cells covering every point, their corners on multiples of the
    /// cell size from the world's origin.
    fn around(points: impl Iterator<Item = Vec2>, character_width: f32) -> Self {
        let cell = Vec2::new(character_width, 1.0);
        let (low, high) = points.fold(
            (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
            |(low, high), point| (low.min(point), high.max(point)),
        );
        let corner = (low / cell).floor() * cell;
        let size = ((high - corner) / cell).ceil();
        Self {
            corner,
            columns: size.x as u32,
            rows: size.y as u32,
            pixel: cell / Vec2::new(PIXELS_ACROSS as f32, PIXELS_DOWN as f32),
        }
    }

    fn width(&self) -> u32 {
        self.columns * PIXELS_ACROSS
    }

    fn height(&self) -> u32 {
        self.rows * PIXELS_DOWN
    }

    /// Row 0 of the image is the top.
    fn pixel_centre(&self, x: u32, y: u32) -> Vec2 {
        let from_bottom = self.height() - 1 - y;
        self.corner + (Vec2::new(x as f32, from_bottom as f32) + 0.5) * self.pixel
    }

    fn pixel_at(&self, point: Vec2) -> Option<(u32, u32)> {
        let offset = ((point - self.corner) / self.pixel).floor();
        let inside = offset.x >= 0.0 && offset.y >= 0.0;
        let (x, from_bottom) = (offset.x as u32, offset.y as u32);
        let inside = inside && x < self.width() && from_bottom < self.height();
        inside.then(|| (x, self.height() - 1 - from_bottom))
    }
}

impl Backdrop {
    pub fn new(surfaces: &[Surface], axes: ViewAxes, character_width: f32) -> Self {
        let corners = surfaces
            .iter()
            .flat_map(|surface| surface.triangles.iter().flatten())
            .map(|vertex| axes.project(vertex.position).truncate());
        let lattice = Lattice::around(corners, character_width);
        let hits = nearest_hits(surfaces, axes, &lattice);
        let image = paint(surfaces, axes, &lattice, &hits, character_width);
        let cells = lattice.columns * lattice.rows;
        let options = ConvertOptions {
            columns: lattice.columns,
            rows: Some(lattice.rows),
            characters: SYMBOLS.to_owned(),
            brighten: BRIGHTEN,
            glow: 0.0,
            matching: Matching::Shape,
            detail: cells / CELLS_PER_DETAIL,
            edges: cells / CELLS_PER_EDGE,
        };
        let art = convert_image(&image, &options).expect("the image has pixels");
        let glyphs = art.frames()[0]
            .glyphs
            .iter()
            .filter_map(|art| placed(art.glyph, axes, &lattice, &hits, character_width))
            .collect::<Vec<_>>();
        let seen = |glyph: &Glyph| axes.project(glyph.position).truncate();
        Self {
            glyphs: Buckets::new(glyphs, seen, BUCKET_SIZE),
        }
    }

    /// The glyphs in `area` of the screen plane, and a few just outside it.
    pub fn glyphs_within(&self, area: ScreenArea) -> impl Iterator<Item = &Glyph> {
        self.glyphs.within(area)
    }

    pub fn len(&self) -> usize {
        self.glyphs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.glyphs.is_empty()
    }
}

/// The art glyph moved onto the surface it was drawn from: the converter puts
/// the image's bottom centre at the origin, y up, one unit per row.
fn placed(
    mut glyph: Glyph,
    axes: ViewAxes,
    lattice: &Lattice,
    hits: &[Option<Hit>],
    character_width: f32,
) -> Option<Glyph> {
    let bottom_centre =
        lattice.corner + Vec2::X * lattice.columns as f32 * character_width / 2.0;
    let on_screen = bottom_centre + glyph.position.truncate();
    let (x, y) = lattice.pixel_at(on_screen)?;
    let hit = hits[(y * lattice.width() + x) as usize]?;
    let lift = glyph.position.z * LAYER_LIFT;
    glyph.position = axes.unproject(on_screen.extend(hit.depth + lift));
    Some(glyph)
}

/// For each pixel, row by row from the top, the surface nearest the camera.
fn nearest_hits(
    surfaces: &[Surface],
    axes: ViewAxes,
    lattice: &Lattice,
) -> Vec<Option<Hit>> {
    let mut hits = vec![None; (lattice.width() * lattice.height()) as usize];
    for (surface_index, surface) in surfaces.iter().enumerate() {
        for (triangle_index, triangle) in surface.triangles.iter().enumerate() {
            let seen = triangle.map(|vertex| axes.project(vertex.position));
            let mut keep = |pixel: usize, depth: f32, weights: Vec3| {
                let nearer = hits[pixel].is_none_or(|hit: Hit| depth > hit.depth);
                if nearer {
                    hits[pixel] = Some(Hit {
                        depth,
                        surface: surface_index,
                        triangle: triangle_index,
                        weights,
                    });
                }
            };
            rasterise(seen, lattice, &mut keep);
        }
    }
    hits
}

/// Calls `keep` for each pixel whose centre the triangle covers, with the
/// triangle's depth and corner weights there.
fn rasterise(
    seen: [Vec3; 3],
    lattice: &Lattice,
    keep: &mut impl FnMut(usize, f32, Vec3),
) {
    let low = seen[0].min(seen[1]).min(seen[2]).truncate();
    let high = seen[0].max(seen[1]).max(seen[2]).truncate();
    let clamp = |point: Vec2| {
        let pixel = ((point - lattice.corner) / lattice.pixel).floor();
        let most = Vec2::new(lattice.width() as f32, lattice.height() as f32) - 1.0;
        pixel.clamp(Vec2::ZERO, most).as_uvec2()
    };
    let (first, last) = (clamp(low), clamp(high));
    for from_bottom in first.y..=last.y {
        for x in first.x..=last.x {
            let y = lattice.height() - 1 - from_bottom;
            let Some(weights) = barycentric(lattice.pixel_centre(x, y), seen) else {
                continue;
            };
            let depth =
                seen[0].z * weights.x + seen[1].z * weights.y + seen[2].z * weights.z;
            keep((y * lattice.width() + x) as usize, depth, weights);
        }
    }
}

/// Each covered pixel in its surface's paint; uncovered pixels are clear.
fn paint(
    surfaces: &[Surface],
    axes: ViewAxes,
    lattice: &Lattice,
    hits: &[Option<Hit>],
    character_width: f32,
) -> RgbaImage {
    RgbaImage::from_fn(lattice.width(), lattice.height(), |x, y| {
        let Some(hit) = hits[(y * lattice.width() + x) as usize] else {
            return Rgba([0, 0, 0, 0]);
        };
        let surface = &surfaces[hit.surface];
        let mut sample = sample_at(
            &surface.triangles[hit.triangle],
            hit.weights,
            axes,
            character_width,
        );
        sample.colour = surface.colour;
        let [red, green, blue] =
            surface.paint.colour(&sample).to_array().map(linear_to_srgb);
        Rgba([red, green, blue, u8::MAX])
    })
}

fn sample_at(
    triangle: &[Vertex; 3],
    weights: Vec3,
    axes: ViewAxes,
    character_width: f32,
) -> Sample<'static> {
    let weights = weights.to_array();
    let blend = |value: fn(&Vertex) -> Vec3| -> Vec3 {
        (0..3)
            .map(|corner| value(&triangle[corner]) * weights[corner])
            .sum()
    };
    let normal = blend(|vertex| vertex.normal).normalize_or(Vec3::Z);
    let uv = (0..3)
        .map(|corner| triangle[corner].uv * weights[corner])
        .sum();
    Sample {
        position: blend(|vertex| vertex.position),
        normal,
        uv,
        colour: Vec3::ONE,
        light: light_at(normal),
        time: 0.0,
        axes,
        turn: Quat::IDENTITY,
        character_width,
        actors: &[],
    }
}

#[cfg(test)]
mod tests {
    use crate::Camera;

    use super::*;
    use crate::world::shapes;

    struct Flat;

    impl Paint for Flat {
        fn colour(&self, _sample: &Sample) -> Vec3 {
            Vec3::ONE
        }
    }

    #[test]
    fn the_lattice_is_fixed_to_the_world() {
        let points = [Vec2::new(0.3, 0.2), Vec2::new(2.9, 3.5)];
        let lattice = Lattice::around(points.into_iter(), 0.5);
        assert_eq!(lattice.corner, Vec2::new(0.0, 0.0));
        assert_eq!((lattice.columns, lattice.rows), (6, 4));
        let centre = lattice.pixel_centre(0, lattice.height() - 1);
        assert!((centre - lattice.pixel / 2.0).length() < 1e-6);
        assert_eq!(lattice.pixel_at(centre), Some((0, lattice.height() - 1)));
    }

    #[test]
    fn glyphs_lie_on_the_surface_they_were_drawn_from() {
        let ground = shapes::ground(6.0, 2);
        let surfaces = [Surface {
            triangles: &ground.triangles,
            paint: &Flat,
            colour: Vec3::ONE,
        }];
        let axes = ViewAxes::of(&Camera::default());
        let backdrop = Backdrop::new(&surfaces, axes, 0.6);
        assert!(backdrop.len() > 50, "{}", backdrop.len());
        let mut glyphs = backdrop.glyphs_within(ScreenArea::everywhere());
        let on_ground = glyphs.all(|glyph| {
            glyph.position.z.abs() < 0.1
                && glyph.position.truncate().abs().max_element() <= 3.5
        });
        assert!(on_ground);
    }
}
