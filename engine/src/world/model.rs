use std::path::Path;

use crate::colour::srgb_to_linear;
use glam::{Mat4, Vec2, Vec3};

use crate::world::skin::{Animation, Skeleton};

/// A triangle mesh with one colour texture, in world axes: z is up. A model
/// from a skinned glTF mesh can also be posed by its animations.
pub struct Model {
    /// In the bind pose.
    pub triangles: Vec<[Vertex; 3]>,
    texture: Option<Texture>,
    rig: Option<Rig>,
    fit: Fit,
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

/// A skeleton, its clips, and each triangle's corners as the file gives them,
/// with the joints that move them.
struct Rig {
    skeleton: Skeleton,
    animations: Vec<Animation>,
    corners: Vec<[Corner; 3]>,
}

/// A vertex in the file's own space: y up and unscaled.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Corner {
    pub(crate) position: Vec3,
    pub(crate) normal: Option<Vec3>,
    pub(crate) uv: Vec2,
    pub(crate) joints: [usize; 4],
    pub(crate) weights: [f32; 4],
}

impl Corner {
    /// The joints' matrices blended by this corner's weights.
    fn skinning(&self, joint_matrices: &[Mat4]) -> Mat4 {
        self.joints
            .iter()
            .zip(self.weights)
            .map(|(&joint, weight)| joint_matrices[joint] * weight)
            .fold(Mat4::ZERO, |sum, matrix| sum + matrix)
    }
}

/// How the file's positions, turned z-up, are moved and scaled to stand on
/// the ground at the asked size.
#[derive(Clone, Copy, Debug)]
struct Fit {
    base: Vec3,
    scale: f32,
}

impl Fit {
    const NONE: Self = Self {
        base: Vec3::ZERO,
        scale: 1.0,
    };

    fn apply(&self, position: Vec3) -> Vec3 {
        (position - self.base) * self.scale
    }
}

impl Model {
    /// A mesh made in code, white all over.
    pub fn from_triangles(triangles: Vec<[Vertex; 3]>) -> Self {
        Self {
            triangles,
            texture: None,
            rig: None,
            fit: Fit::NONE,
        }
    }

    /// The first mesh in a glTF file, in its bind pose, scaled so its longest
    /// side is `size` units, standing on the ground and centred over the
    /// origin.
    pub fn load(path: &Path, size: f32) -> Result<Self, gltf::Error> {
        let (document, buffers, images) = gltf::import(path)?;
        let mesh = document.meshes().next();
        let mut corners = Vec::new();
        let mut texture = None;
        for primitive in mesh.iter().flat_map(|mesh| mesh.primitives()) {
            corners.extend(read_corners(&primitive, &buffers));
            texture = texture.or_else(|| base_colour(&primitive, &images));
        }
        let unfitted: Vec<[Vertex; 3]> = corners
            .iter()
            .map(|triangle| triangle.map(bind_vertex))
            .collect();
        let fit = fit(&unfitted, size);
        let rig = skin_of(&document, mesh.as_ref()).map(|skin| Rig {
            skeleton: Skeleton::read(&document, &skin, &buffers),
            animations: Animation::read_all(&document, &buffers),
            corners: corners.clone(),
        });
        let triangles = corners
            .iter()
            .map(|triangle| shape(triangle, |corner| fit.apply(z_up(corner.position))))
            .collect();
        Ok(Self {
            triangles,
            texture,
            rig,
            fit,
        })
    }

    pub fn animations(&self) -> &[Animation] {
        self.rig.as_ref().map_or(&[], |rig| &rig.animations)
    }

    /// The number of the animation called `name`, for `posed`.
    pub fn animation(&self, name: &str) -> Option<usize> {
        self.animations().iter().position(|clip| clip.name == name)
    }

    /// The triangles as animation number `animation` poses them `time`
    /// seconds in, looping. Without that animation, the skeleton's rest pose;
    /// without a rig, the bind pose. Each triangle keeps its place in the list.
    pub fn posed(&self, animation: usize, time: f32) -> Vec<[Vertex; 3]> {
        let Some(rig) = &self.rig else {
            return self.triangles.clone();
        };
        let clip = rig.animations.get(animation);
        let duration = clip.map_or(1.0, |clip| clip.duration.max(1e-3));
        let joints = rig.skeleton.joint_matrices(clip, time.rem_euclid(duration));
        let posed = |corner: &Corner| {
            let moved = corner.skinning(&joints).transform_point3(corner.position);
            self.fit.apply(z_up(moved))
        };
        rig.corners
            .iter()
            .map(|triangle| {
                let mut posed_triangle = shape(triangle, posed);
                let turn_normals = triangle.iter().zip(posed_triangle.iter_mut());
                for (corner, vertex) in turn_normals {
                    if let Some(normal) = corner.normal {
                        let turned = corner.skinning(&joints).transform_vector3(normal);
                        vertex.normal = z_up(turned).normalize_or(Vec3::Z);
                    }
                }
                posed_triangle
            })
            .collect()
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
}

/// The triangle with each corner where `position` puts it. Corners without a
/// normal get the triangle's flat normal, as glTF specifies.
fn shape(triangle: &[Corner; 3], position: impl Fn(&Corner) -> Vec3) -> [Vertex; 3] {
    let mut vertices = triangle.map(|corner| Vertex {
        position: position(&corner),
        normal: corner.normal.map_or(Vec3::Z, z_up),
        uv: corner.uv,
    });
    if triangle[0].normal.is_none() {
        use_flat_normal(&mut vertices);
    }
    vertices
}

fn bind_vertex(corner: Corner) -> Vertex {
    Vertex {
        position: z_up(corner.position),
        normal: Vec3::Z,
        uv: corner.uv,
    }
}

/// The skin of the node that shows `mesh`, if it has one.
fn skin_of<'a>(
    document: &'a gltf::Document,
    mesh: Option<&gltf::Mesh>,
) -> Option<gltf::Skin<'a>> {
    let mesh = mesh?.index();
    document
        .nodes()
        .find(|node| node.mesh().is_some_and(|shown| shown.index() == mesh))
        .and_then(|node| node.skin())
}

/// Scales the longest side to `size` and stands the mesh on the ground over
/// the origin.
fn fit(triangles: &[[Vertex; 3]], size: f32) -> Fit {
    let positions = triangles.iter().flatten().map(|vertex| vertex.position);
    let (minimum, maximum) = positions.fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(minimum, maximum), position| (minimum.min(position), maximum.max(position)),
    );
    Fit {
        base: Vec3::new(
            (minimum.x + maximum.x) / 2.0,
            (minimum.y + maximum.y) / 2.0,
            minimum.z,
        ),
        scale: size / (maximum - minimum).max_element(),
    }
}

/// glTF is y-up and the world is z-up: a quarter turn around x.
pub(crate) fn z_up(position: Vec3) -> Vec3 {
    Vec3::new(position.x, -position.z, position.y)
}

pub(crate) fn read_corners(
    primitive: &gltf::Primitive,
    buffers: &[gltf::buffer::Data],
) -> Vec<[Corner; 3]> {
    let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
    let Some(positions) = reader.read_positions() else {
        return Vec::new();
    };
    let positions: Vec<Vec3> = positions.map(Vec3::from).collect();
    let count = positions.len();
    let normals: Option<Vec<Vec3>> = reader
        .read_normals()
        .map(|normals| normals.map(Vec3::from).collect());
    let uvs: Vec<Vec2> = match reader.read_tex_coords(0) {
        Some(uvs) => uvs.into_f32().map(Vec2::from).collect(),
        None => vec![Vec2::ZERO; count],
    };
    let joints: Vec<[usize; 4]> = match reader.read_joints(0) {
        Some(joints) => joints.into_u16().map(|set| set.map(usize::from)).collect(),
        None => vec![[0; 4]; count],
    };
    let weights: Vec<[f32; 4]> = match reader.read_weights(0) {
        Some(weights) => weights.into_f32().collect(),
        None => vec![[1.0, 0.0, 0.0, 0.0]; count],
    };
    let indices: Vec<usize> = match reader.read_indices() {
        Some(indices) => indices.into_u32().map(|index| index as usize).collect(),
        None => (0..count).collect(),
    };
    let corner = |index: usize| Corner {
        position: positions[index],
        normal: normals.as_ref().map(|normals| normals[index]),
        uv: uvs[index],
        joints: joints[index],
        weights: weights[index],
    };
    let (triangles, _) = indices.as_chunks::<3>();
    triangles
        .iter()
        .map(|triangle| triangle.map(corner))
        .collect()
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

    const FOX: &str =
        concat!(env!("CARGO_MANIFEST_DIR"), "/../game/assets/models/Fox.glb");

    fn fox() -> Model {
        Model::load(Path::new(FOX), 10.0).unwrap()
    }

    #[test]
    fn the_fox_loads_standing_on_the_ground() {
        let fox = fox();
        let positions: Vec<Vec3> =
            fox.triangles.iter().flatten().map(|v| v.position).collect();
        let lowest = positions.iter().map(|p| p.z).fold(f32::MAX, f32::min);
        let highest = positions.iter().map(|p| p.z).fold(f32::MIN, f32::max);
        assert!(lowest.abs() < 1e-4);
        assert!(highest > 1.0 && highest <= 10.0 + 1e-4);
        assert!(fox.texture.is_some());
    }

    #[test]
    fn the_rest_pose_is_the_bind_pose() {
        let fox = fox();
        let rest = fox.posed(usize::MAX, 0.0);
        let farthest = rest
            .iter()
            .flatten()
            .zip(fox.triangles.iter().flatten())
            .map(|(posed, bound)| posed.position.distance(bound.position))
            .fold(0.0, f32::max);
        assert!(farthest < 1e-3, "{farthest}");
    }

    #[test]
    fn the_fox_walks() {
        let fox = fox();
        let names: Vec<&str> =
            fox.animations().iter().map(|clip| &*clip.name).collect();
        assert_eq!(names, ["Survey", "Walk", "Run"]);
        let walk = 1;
        let start = fox.posed(walk, 0.0);
        let later = fox.posed(walk, fox.animations()[walk].duration / 2.0);
        let moved = start
            .iter()
            .flatten()
            .zip(later.iter().flatten())
            .map(|(first, second)| first.position.distance(second.position))
            .fold(0.0, f32::max);
        assert!(moved > 0.2, "{moved}");
        let looped = fox.posed(walk, fox.animations()[walk].duration);
        assert!(looped[0][0].position.distance(start[0][0].position) < 1e-3);
    }
}
