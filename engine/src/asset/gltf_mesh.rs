use glam::{Vec2, Vec3};

use super::{AssetError, GltfFile, Part, Vertex, axes};

/// One part per primitive, with positions and normals in Blender axes. `joints`
/// turns a vertex's skin joint number into the rig's joint number.
pub fn mesh_parts(
    file: &GltfFile,
    mesh: gltf::Mesh,
    joints: &[u8],
) -> Result<Vec<Part>, AssetError> {
    let parts = mesh
        .primitives()
        .map(|primitive| primitive_part(file, &primitive, joints));
    Ok(parts
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect())
}

/// One entry per vertex in each column.
struct Columns {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    uvs: Vec<Vec2>,
    colours: Vec<Vec3>,
    skin: Vec<JointsAndWeights>,
}

fn primitive_part(
    file: &GltfFile,
    primitive: &gltf::Primitive,
    joints: &[u8],
) -> Result<Option<Part>, AssetError> {
    let reader = primitive.reader(|buffer| file.buffer(buffer));
    let triangles = primitive.mode() == gltf::mesh::Mode::Triangles;
    let Some(positions) = reader.read_positions().filter(|_| triangles) else {
        return Ok(None);
    };
    let positions: Vec<Vec3> = positions.map(axes::point).collect();
    let indices = read_indices(&reader, positions.len());
    let normals = match reader.read_normals() {
        Some(normals) => normals.map(axes::point).collect(),
        None => smooth_normals(&positions, &indices),
    };
    let material = primitive.material();
    let count = positions.len();
    let columns = Columns {
        skin: read_skin(&reader, joints, count)?,
        uvs: read_uvs(&reader, uv_set(&material), count),
        colours: read_colours(&reader, &material, count),
        positions,
        normals,
    };
    Ok(Some(Part {
        material: material_name(&material),
        texture: file.texture(&material),
        vertices: columns.into_vertices(),
        indices,
    }))
}

impl Columns {
    fn into_vertices(self) -> Vec<Vertex> {
        (0..self.positions.len())
            .map(|at| Vertex {
                position: self.positions[at],
                normal: self.normals[at],
                uv: self.uvs[at],
                colour: self.colours[at],
                joints: self.skin[at].0,
                weights: self.skin[at].1,
            })
            .collect()
    }
}

fn read_indices<'a, 's, F>(reader: &Reader<'a, 's, F>, count: usize) -> Vec<u32>
where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'s [u8]>,
{
    match reader.read_indices() {
        Some(indices) => indices.into_u32().collect(),
        None => (0..count as u32).collect(),
    }
}

type JointsAndWeights = ([u8; 4], [u8; 4]);

type Reader<'a, 's, F> = gltf::mesh::Reader<'a, 's, F>;

/// The set of UVs that a material's texture lies on.
fn uv_set(material: &gltf::Material) -> u32 {
    let texture = material.pbr_metallic_roughness().base_color_texture();
    texture.map_or(0, |texture| texture.tex_coord())
}

/// UV v counts up from the bottom in Blender and down from the top in glTF.
fn read_uvs<'a, 's, F>(reader: &Reader<'a, 's, F>, set: u32, count: usize) -> Vec<Vec2>
where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'s [u8]>,
{
    let uvs = reader
        .read_tex_coords(set)
        .map(|uvs| uvs.into_f32().map(|[u, v]| Vec2::new(u, 1.0 - v)).collect());
    padded(uvs, count, Vec2::ZERO)
}

/// The material's base colour times the vertex colour.
fn read_colours<'a, 's, F>(
    reader: &Reader<'a, 's, F>,
    material: &gltf::Material,
    count: usize,
) -> Vec<Vec3>
where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'s [u8]>,
{
    let [red, green, blue, _] = material.pbr_metallic_roughness().base_color_factor();
    let tint = Vec3::new(red, green, blue);
    let colours = reader
        .read_colors(0)
        .map(|colours| colours.into_rgb_f32().map(Vec3::from).collect());
    let colours = padded(colours, count, Vec3::ONE);
    colours.into_iter().map(|colour| colour * tint).collect()
}

/// Joints and weights per vertex, with joints turned into the rig's numbers.
fn read_skin<'a, 's, F>(
    reader: &Reader<'a, 's, F>,
    joints: &[u8],
    count: usize,
) -> Result<Vec<JointsAndWeights>, AssetError>
where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'s [u8]>,
{
    let weights = reader
        .read_weights(0)
        .map(|weights| weights.into_f32().map(quantise).collect());
    let weights = padded(weights, count, [0; 4]);
    let Some(read) = reader.read_joints(0) else {
        return Ok(vec![([0; 4], [0; 4]); count]);
    };
    read.into_u16()
        .zip(weights)
        .map(|(four, weights)| Ok((remap_joints(four, joints)?, weights)))
        .collect()
}

fn remap_joints(four: [u16; 4], joints: &[u8]) -> Result<[u8; 4], AssetError> {
    let remap = |joint: u16| {
        let found = joints.get(usize::from(joint));
        found.copied().ok_or(AssetError::JointOutOfSkin { joint })
    };
    Ok([
        remap(four[0])?,
        remap(four[1])?,
        remap(four[2])?,
        remap(four[3])?,
    ])
}

fn padded<T: Clone>(values: Option<Vec<T>>, count: usize, fill: T) -> Vec<T> {
    let mut values = values.unwrap_or_default();
    values.resize(count, fill);
    values
}

/// Blender names copies `Name.001`; they are the same material.
fn material_name(material: &gltf::Material) -> String {
    let name = material.name().unwrap_or("default");
    match name.rsplit_once('.') {
        Some((base, suffix)) if is_copy_suffix(suffix) => base.to_string(),
        _ => name.to_string(),
    }
}

fn is_copy_suffix(suffix: &str) -> bool {
    suffix.len() == 3 && suffix.bytes().all(|byte| byte.is_ascii_digit())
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

/// Area-weighted average of the faces around each vertex.
fn smooth_normals(positions: &[Vec3], indices: &[u32]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; positions.len()];
    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(|i| i as usize);
        let (Some(&pa), Some(&pb), Some(&pc)) =
            (positions.get(a), positions.get(b), positions.get(c))
        else {
            continue;
        };
        let face = (pb - pa).cross(pc - pa);
        [a, b, c].iter().for_each(|&at| normals[at] += face);
    }
    normals
        .into_iter()
        .map(|normal| normal.try_normalize().unwrap_or(Vec3::Z))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantised_weights_sum_to_255() {
        let weights = quantise([0.3333, 0.3333, 0.3334, 0.0]);
        assert_eq!(weights.iter().map(|&w| u32::from(w)).sum::<u32>(), 255);
        assert_eq!(quantise([0.0; 4]), [0; 4]);
    }

    #[test]
    fn copy_suffix_is_only_three_digits() {
        assert!(is_copy_suffix("001"));
        assert!(!is_copy_suffix("01"));
        assert!(!is_copy_suffix("abc"));
    }

    #[test]
    fn flat_triangle_gets_its_face_normal() {
        let corners = [Vec3::ZERO, Vec3::X, Vec3::Y];
        let normals = smooth_normals(&corners, &[0, 1, 2]);
        assert!(normals.iter().all(|&normal| normal == Vec3::Z));
    }
}
