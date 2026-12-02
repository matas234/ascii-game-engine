use std::f32::consts::{PI, TAU};

use engine::glam::{Vec2, Vec3};

use crate::model::{Model, Vertex};

/// A sphere of `radius` resting on the ground over the origin. Its uv runs
/// around it in u and from the bottom to the top in v.
pub fn sphere(radius: f32, rings: u32, segments: u32) -> Model {
    let vertex = |segment: u32, ring: u32| {
        let uv =
            Vec2::new(segment as f32 / segments as f32, ring as f32 / rings as f32);
        let latitude = -PI / 2.0 + uv.y * PI;
        let across = Vec2::from_angle(uv.x * TAU) * latitude.cos();
        let normal = across.extend(latitude.sin());
        Vertex {
            position: normal * radius + Vec3::Z * radius,
            normal,
            uv,
        }
    };
    Model::from_triangles(grid(segments, rings, vertex))
}

/// A flat square of ground, `size` units across, centred on the origin. Its
/// uv runs from 0 to 1 across it.
pub fn ground(size: f32, cells: u32) -> Model {
    let vertex = |column: u32, row: u32| {
        let uv = Vec2::new(column as f32, row as f32) / cells as f32;
        Vertex {
            position: ((uv - 0.5) * size).extend(0.0),
            normal: Vec3::Z,
            uv,
        }
    };
    Model::from_triangles(grid(cells, cells, vertex))
}

/// A hut standing over `at`: walls `size` across, deep and tall, with a
/// gable at the front and back, and a roof rising `rise` to a ridge that runs
/// front to back, reaching `overhang` past the walls. Returns the walls and
/// the roof.
pub fn hut(at: Vec3, size: Vec3, rise: f32, overhang: f32) -> (Model, Model) {
    let Vec3 { x, y, z: height } = size / 2.0;
    let height = height * 2.0;
    let at_height = |x: f32, y: f32, z: f32| at + Vec3::new(x, y, z);
    let corner = |x: f32, y: f32| [0.0, height].map(|z| at_height(x, y, z));
    let [[south_west, south_west_top], [south_east, south_east_top]] =
        [corner(-x, -y), corner(x, -y)];
    let [[north_east, north_east_top], [north_west, north_west_top]] =
        [corner(x, y), corner(-x, y)];
    let mut walls = Vec::new();
    walls.extend(quad([
        south_west,
        south_east,
        south_east_top,
        south_west_top,
    ]));
    walls.extend(quad([
        south_east,
        north_east,
        north_east_top,
        south_east_top,
    ]));
    walls.extend(quad([
        north_east,
        north_west,
        north_west_top,
        north_east_top,
    ]));
    walls.extend(quad([
        north_west,
        south_west,
        south_west_top,
        north_west_top,
    ]));
    let ridge = height + rise;
    walls.push(flat([
        south_west_top,
        south_east_top,
        at_height(0.0, -y, ridge),
    ]));
    walls.push(flat([
        north_east_top,
        north_west_top,
        at_height(0.0, y, ridge),
    ]));
    let (eave_x, eave_y) = (x + overhang, y + overhang);
    let eave = |x: f32, y: f32| at_height(x, y, height);
    let [ridge_south, ridge_north] =
        [-eave_y, eave_y].map(|y| at_height(0.0, y, ridge));
    let mut roof = Vec::new();
    roof.extend(quad([
        eave(-eave_x, -eave_y),
        ridge_south,
        ridge_north,
        eave(-eave_x, eave_y),
    ]));
    roof.extend(quad([
        eave(eave_x, eave_y),
        ridge_north,
        ridge_south,
        eave(eave_x, -eave_y),
    ]));
    (Model::from_triangles(walls), Model::from_triangles(roof))
}

/// Two triangles for corners anticlockwise as seen from the side they face.
fn quad([a, b, c, d]: [Vec3; 4]) -> [[Vertex; 3]; 2] {
    [flat([a, b, c]), flat([a, c, d])]
}

/// A triangle with one normal, facing the side its corners run anticlockwise.
fn flat(corners: [Vec3; 3]) -> [Vertex; 3] {
    let [a, b, c] = corners;
    let normal = (b - a).cross(c - a).normalize_or(Vec3::Z);
    corners.map(|position| Vertex {
        position,
        normal,
        uv: Vec2::ZERO,
    })
}

/// Two triangles for each cell of a grid of vertices, facing the way the
/// columns and rows turn.
pub fn grid(
    columns: u32,
    rows: u32,
    vertex: impl Fn(u32, u32) -> Vertex,
) -> Vec<[Vertex; 3]> {
    let cells = (0..rows).flat_map(|row| (0..columns).map(move |column| (column, row)));
    cells
        .flat_map(|(column, row)| {
            let [a, b, c, d] = [(0, 0), (1, 0), (1, 1), (0, 1)]
                .map(|(right, up)| vertex(column + right, row + up));
            [[a, b, c], [a, c, d]]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outward(triangle: &[Vertex; 3]) -> bool {
        let [a, b, c] = triangle.map(|vertex| vertex.position);
        let facing = (b - a).cross(c - a);
        let normal: Vec3 = triangle.iter().map(|vertex| vertex.normal).sum();
        // The triangles at the poles have no area, so no facing.
        facing.length() < 1e-5 || facing.dot(normal) >= 0.0
    }

    #[test]
    fn the_sphere_rests_on_the_ground_and_faces_out() {
        let sphere = sphere(2.0, 8, 16);
        assert_eq!(sphere.triangles.len(), 8 * 16 * 2);
        let lowest = sphere
            .triangles
            .iter()
            .flatten()
            .map(|vertex| vertex.position.z)
            .fold(f32::MAX, f32::min);
        assert!(lowest.abs() < 1e-5);
        assert!(sphere.triangles.iter().all(outward));
    }

    #[test]
    fn the_hut_faces_out_and_its_roof_faces_up() {
        let (walls, roof) =
            hut(Vec3::new(5.0, 5.0, 0.0), Vec3::new(4.0, 3.0, 2.0), 1.5, 0.3);
        assert_eq!(walls.triangles.len(), 10);
        assert_eq!(roof.triangles.len(), 4);
        let centre = Vec3::new(5.0, 5.0, 1.5);
        let faces_out = |triangle: &[Vertex; 3]| {
            let middle: Vec3 =
                triangle.iter().map(|vertex| vertex.position).sum::<Vec3>() / 3.0;
            triangle[0].normal.dot(middle - centre) > 0.0
        };
        assert!(walls.triangles.iter().all(faces_out));
        assert!(
            roof.triangles
                .iter()
                .all(|triangle| triangle[0].normal.z > 0.0)
        );
    }

    #[test]
    fn the_ground_faces_up() {
        let ground = ground(10.0, 4);
        assert_eq!(ground.triangles.len(), 32);
        assert!(ground.triangles.iter().all(outward));
    }
}
