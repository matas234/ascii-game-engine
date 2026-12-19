use std::sync::Arc;

use bevy::mesh::{Indices, Mesh, MeshVertexAttribute, VertexAttributeValues};
use glam::{Vec2, Vec3};

use super::Texture;

/// Triangles that share a material and a texture.
#[derive(Clone, Debug)]
pub(crate) struct PartMesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub texture: Option<Arc<Texture>>,
    pub bounds: Bounds,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    /// `v` counts up from the bottom, as in Blender.
    pub uv: Vec2,
    /// Base colour, linear RGB.
    pub colour: Vec3,
    pub joints: [u8; 4],
    /// Out of 255. All zero on a vertex that no joint moves.
    pub weights: [u8; 4],
}

/// What a glTF material adds to the colour of a mesh.
#[derive(Clone, Debug)]
pub(crate) struct Tint {
    pub colour: Vec3,
    pub texture: Option<Arc<Texture>>,
}

/// A ball around a mesh at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bounds {
    pub centre: Vec3,
    pub radius: f32,
    /// Of the box around the mesh, without any reach of its animations.
    pub size: Vec3,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum MeshError {
    #[error("it has no {0}")]
    Missing(&'static str),
    #[error("it has another number of {0} than of positions")]
    Uneven(&'static str),
    #[error("its indices go past its last vertex")]
    IndexOutOfRange,
    #[error("a joint's number is above 255")]
    TooManyJoints,
}

// An animation can reach past the pose the bounds are measured in.
const ANIMATED_REACH: f32 = 1.5;

impl Default for Tint {
    fn default() -> Self {
        Self {
            colour: Vec3::ONE,
            texture: None,
        }
    }
}

impl PartMesh {
    pub fn new(mesh: &Mesh, tint: Tint) -> Result<Self, MeshError> {
        let vertices = read_vertices(mesh, tint.colour)?;
        let indices = read_indices(mesh, vertices.len())?;
        let is_animated = vertices.iter().any(|vertex| vertex.weights != [0; 4]);
        Ok(Self {
            bounds: Bounds::around(&vertices, is_animated),
            vertices,
            indices,
            texture: tint.texture,
        })
    }
}

impl Bounds {
    fn around(vertices: &[Vertex], is_animated: bool) -> Self {
        let positions = || vertices.iter().map(|vertex| vertex.position);
        let lowest = positions().reduce(Vec3::min).unwrap_or_default();
        let highest = positions().reduce(Vec3::max).unwrap_or_default();
        let reach = if is_animated { ANIMATED_REACH } else { 1.0 };
        Self {
            centre: (lowest + highest) / 2.0,
            radius: lowest.distance(highest) / 2.0 * reach,
            size: highest - lowest,
        }
    }
}

fn read_vertices(mesh: &Mesh, tint: Vec3) -> Result<Vec<Vertex>, MeshError> {
    let positions = read_vec3(mesh, Mesh::ATTRIBUTE_POSITION, "positions")?;
    let count = positions.len();
    let normals = read_vec3(mesh, Mesh::ATTRIBUTE_NORMAL, "normals")?;
    let uvs = padded(read_uvs(mesh), count, Vec2::ZERO, "uvs")?;
    let colours = padded(read_colours(mesh), count, Vec3::ONE, "colours")?;
    let joints = padded(read_joints(mesh)?, count, [0; 4], "joints")?;
    let weights = padded(read_weights(mesh), count, [0; 4], "weights")?;
    if normals.len() != count {
        return Err(MeshError::Uneven("normals"));
    }
    let vertices = (0..count).map(|at| Vertex {
        position: positions[at],
        normal: normals[at],
        uv: uvs[at],
        colour: colours[at] * tint,
        joints: joints[at],
        weights: weights[at],
    });
    Ok(vertices.collect())
}

fn read_indices(mesh: &Mesh, count: usize) -> Result<Vec<u32>, MeshError> {
    let indices: Vec<u32> = match mesh.indices() {
        Some(Indices::U16(indices)) => indices.iter().copied().map(u32::from).collect(),
        Some(Indices::U32(indices)) => indices.clone(),
        None => (0..count as u32).collect(),
    };
    let in_range = indices.iter().all(|&index| (index as usize) < count);
    in_range
        .then_some(indices)
        .ok_or(MeshError::IndexOutOfRange)
}

fn read_vec3(
    mesh: &Mesh,
    attribute: MeshVertexAttribute,
    name: &'static str,
) -> Result<Vec<Vec3>, MeshError> {
    let values = mesh.attribute(attribute);
    let values = values.and_then(VertexAttributeValues::as_float3);
    let values = values.ok_or(MeshError::Missing(name))?;
    Ok(values.iter().copied().map(Vec3::from).collect())
}

/// `v` counts down from the top in a Bevy mesh.
fn read_uvs(mesh: &Mesh) -> Option<Vec<Vec2>> {
    match mesh.attribute(Mesh::ATTRIBUTE_UV_0)? {
        VertexAttributeValues::Float32x2(uvs) => {
            Some(uvs.iter().map(|&[u, v]| Vec2::new(u, 1.0 - v)).collect())
        }
        _ => None,
    }
}

fn read_colours(mesh: &Mesh) -> Option<Vec<Vec3>> {
    match mesh.attribute(Mesh::ATTRIBUTE_COLOR)? {
        VertexAttributeValues::Float32x4(colours) => {
            let rgb = colours
                .iter()
                .map(|&[red, green, blue, _]| [red, green, blue]);
            Some(rgb.map(Vec3::from).collect())
        }
        _ => None,
    }
}

fn read_joints(mesh: &Mesh) -> Result<Option<Vec<[u8; 4]>>, MeshError> {
    let Some(VertexAttributeValues::Uint16x4(joints)) =
        mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX)
    else {
        return Ok(None);
    };
    let narrow = |joint: u16| u8::try_from(joint).map_err(|_| MeshError::TooManyJoints);
    let narrowed = joints
        .iter()
        .map(|&[a, b, c, d]| Ok([narrow(a)?, narrow(b)?, narrow(c)?, narrow(d)?]));
    narrowed.collect::<Result<_, _>>().map(Some)
}

fn read_weights(mesh: &Mesh) -> Option<Vec<[u8; 4]>> {
    match mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)? {
        VertexAttributeValues::Float32x4(weights) => {
            Some(weights.iter().copied().map(quantise).collect())
        }
        _ => None,
    }
}

fn padded<T: Clone>(
    values: Option<Vec<T>>,
    count: usize,
    fill: T,
    name: &'static str,
) -> Result<Vec<T>, MeshError> {
    let values = values.unwrap_or_else(|| vec![fill; count]);
    match values.len() == count {
        true => Ok(values),
        false => Err(MeshError::Uneven(name)),
    }
}

/// Weights that sum to exactly 255, or all zero when nothing moves the vertex.
fn quantise(weights: [f32; 4]) -> [u8; 4] {
    let total: f32 = weights.iter().sum();
    if total <= 0.0 {
        return [0; 4];
    }
    let mut bytes = weights.map(|weight| (weight / total * 255.0).round() as u8);
    let sum: i32 = bytes.iter().map(|&byte| i32::from(byte)).sum();
    let strongest = (0..4).max_by_key(|&at| bytes[at]).unwrap_or(0);
    bytes[strongest] = (i32::from(bytes[strongest]) + 255 - sum).clamp(0, 255) as u8;
    bytes
}

#[cfg(test)]
mod tests {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::PrimitiveTopology;

    use super::*;

    fn triangle() -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0]],
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 3])
    }

    #[test]
    fn a_mesh_takes_the_colour_of_its_material() {
        let tint = Tint {
            colour: Vec3::new(0.5, 0.25, 1.0),
            texture: None,
        };
        let part = PartMesh::new(&triangle(), tint).unwrap();
        assert_eq!(part.indices, [0, 1, 2]);
        assert_eq!(part.vertices[1].colour, Vec3::new(0.5, 0.25, 1.0));
        assert_eq!(part.bounds.centre, Vec3::new(1.0, 1.0, 0.0));
    }

    #[test]
    fn a_broken_mesh_is_an_error() {
        let mut mesh = triangle();
        mesh.insert_indices(Indices::U32(vec![0, 1, 3]));
        let error = PartMesh::new(&mesh, Tint::default()).unwrap_err();
        assert_eq!(error, MeshError::IndexOutOfRange);
        mesh.remove_attribute(Mesh::ATTRIBUTE_NORMAL);
        let error = PartMesh::new(&mesh, Tint::default()).unwrap_err();
        assert_eq!(error, MeshError::Missing("normals"));
    }

    #[test]
    fn quantised_weights_sum_to_255() {
        let weights = quantise([0.3333, 0.3333, 0.3334, 0.0]);
        assert_eq!(weights.iter().map(|&w| u32::from(w)).sum::<u32>(), 255);
        assert_eq!(quantise([0.0; 4]), [0; 4]);
    }
}
