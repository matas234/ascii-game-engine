use std::path::Path;

use engine::colour::srgb_to_linear;
use engine::glam::{Vec2, Vec3};

/// A triangle mesh with one colour texture, in world axes: z is up.
pub struct Model {
    pub triangles: Vec<[Vertex; 3]>,
    texture: Option<Texture>,
}

#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
}

/// Linear colours, row by row from the top.
struct Texture {
    width: u32,
    height: u32,
    pixels: Vec<Vec3>,
}

impl Model {
    /// A mesh made in code, white all over.
    pub fn from_triangles(triangles: Vec<[Vertex; 3]>) -> Self {
        Self {
            triangles,
            texture: None,
        }
    }

    /// The first mesh in a glTF file, in its bind pose, scaled so its longest
    /// side is `size` units, standing on the ground and centred over the
    /// origin.
    pub fn load(path: &Path, size: f32) -> Result<Self, gltf::Error> {
        let (document, buffers, images) = gltf::import(path)?;
        let mut triangles = Vec::new();
        let mut texture = None;
        let primitives = document
            .meshes()
            .next()
            .into_iter()
            .flat_map(|mesh| mesh.primitives());
        for primitive in primitives {
            triangles.extend(read_triangles(&primitive, &buffers));
            texture = texture.or_else(|| base_colour(&primitive, &images));
        }
        let mut model = Self { triangles, texture };
        model.fit(size);
        Ok(model)
    }

    /// The texture's colour at `uv`, or white without a texture.
    pub fn colour_at(&self, uv: Vec2) -> Vec3 {
        let Some(texture) = &self.texture else {
            return Vec3::ONE;
        };
        let wrapped = uv - uv.floor();
        let x = ((wrapped.x * texture.width as f32) as u32).min(texture.width - 1);
        let y = ((wrapped.y * texture.height as f32) as u32).min(texture.height - 1);
        texture.pixels[(y * texture.width + x) as usize]
    }

    fn fit(&mut self, size: f32) {
        let positions = self
            .triangles
            .iter()
            .flatten()
            .map(|vertex| vertex.position);
        let (minimum, maximum) = positions.fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(minimum, maximum), position| {
                (minimum.min(position), maximum.max(position))
            },
        );
        let scale = size / (maximum - minimum).max_element();
        let base = Vec3::new(
            (minimum.x + maximum.x) / 2.0,
            (minimum.y + maximum.y) / 2.0,
            minimum.z,
        );
        for vertex in self.triangles.iter_mut().flatten() {
            vertex.position = (vertex.position - base) * scale;
        }
    }
}

/// glTF is y-up and the world is z-up: a quarter turn around x.
fn z_up([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x, -z, y)
}

fn read_triangles(
    primitive: &gltf::Primitive,
    buffers: &[gltf::buffer::Data],
) -> Vec<[Vertex; 3]> {
    let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
    let Some(positions) = reader.read_positions() else {
        return Vec::new();
    };
    let positions: Vec<Vec3> = positions.map(z_up).collect();
    let normals: Option<Vec<Vec3>> = reader
        .read_normals()
        .map(|normals| normals.map(z_up).collect());
    let uvs: Vec<Vec2> = match reader.read_tex_coords(0) {
        Some(uvs) => uvs.into_f32().map(Vec2::from).collect(),
        None => vec![Vec2::ZERO; positions.len()],
    };
    let indices: Vec<usize> = match reader.read_indices() {
        Some(indices) => indices.into_u32().map(|index| index as usize).collect(),
        None => (0..positions.len()).collect(),
    };
    let vertex = |index: usize| Vertex {
        position: positions[index],
        normal: normals.as_ref().map_or(Vec3::Z, |normals| normals[index]),
        uv: uvs[index],
    };
    let (corners, _) = indices.as_chunks::<3>();
    let mut triangles: Vec<[Vertex; 3]> =
        corners.iter().map(|corners| corners.map(vertex)).collect();
    if normals.is_none() {
        triangles.iter_mut().for_each(use_flat_normal);
    }
    triangles
}

/// glTF shades a mesh without normals flat: each triangle faces one way.
fn use_flat_normal(triangle: &mut [Vertex; 3]) {
    let [a, b, c] = triangle.map(|vertex| vertex.position);
    let normal = (b - a).cross(c - a).normalize_or(Vec3::Z);
    for vertex in triangle {
        vertex.normal = normal;
    }
}

fn base_colour(
    primitive: &gltf::Primitive,
    images: &[gltf::image::Data],
) -> Option<Texture> {
    let info = primitive
        .material()
        .pbr_metallic_roughness()
        .base_color_texture()?;
    let image = &images[info.texture().source().index()];
    let channels = match image.format {
        gltf::image::Format::R8G8B8 => 3,
        gltf::image::Format::R8G8B8A8 => 4,
        _ => return None,
    };
    let linear =
        |pixel: &[u8]| Vec3::from_array([0, 1, 2].map(|i| srgb_to_linear(pixel[i])));
    let pixels = image.pixels.chunks_exact(channels).map(linear).collect();
    Some(Texture {
        width: image.width,
        height: image.height,
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/models/Fox.glb");

    #[test]
    fn the_fox_loads_standing_on_the_ground() {
        let fox = Model::load(Path::new(FOX), 10.0).unwrap();
        let positions: Vec<Vec3> =
            fox.triangles.iter().flatten().map(|v| v.position).collect();
        let lowest = positions.iter().map(|p| p.z).fold(f32::MAX, f32::min);
        let highest = positions.iter().map(|p| p.z).fold(f32::MIN, f32::max);
        println!("{} triangles, height {highest}", fox.triangles.len());
        assert!(lowest.abs() < 1e-4);
        assert!(highest > 1.0 && highest <= 10.0 + 1e-4);
        assert!(fox.texture.is_some());
    }
}
