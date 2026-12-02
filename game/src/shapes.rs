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
    fn the_ground_faces_up() {
        let ground = ground(10.0, 4);
        assert_eq!(ground.triangles.len(), 32);
        assert!(ground.triangles.iter().all(outward));
    }
}
