use std::fmt;
use std::path::Path;

use glam::{Mat3, Mat4, Vec3};
use serde_json::{Map, Value};

use crate::world::model::{Corner, Vertex, read_corners, z_up};

/// How many characters tall one metre in Blender is, unless the level's
/// scene sets `characters_per_metre`.
pub const CHARACTERS_PER_METRE: f32 = 8.0;

/// A level made in Blender and exported as glTF: every object where it was
/// placed, its faces grouped by material, and the empties as markers.
pub struct Level {
    pub parts: Vec<Part>,
    pub markers: Vec<Marker>,
    /// World units to a Blender metre, for lengths in custom properties.
    pub characters_per_metre: f32,
}

/// The faces of one object that share a material, in the world.
pub struct Part {
    /// The Blender object's name.
    pub object: String,
    /// The material's name, without the `.001` Blender adds to copies.
    pub material: String,
    /// The material's custom properties.
    pub properties: Map<String, Value>,
    /// The material's Base Color, linear RGB.
    pub colour: Vec3,
    pub triangles: Vec<[Vertex; 3]>,
}

/// An empty in Blender: a place, a heading and custom properties the game
/// reads, such as where the player starts.
pub struct Marker {
    pub name: String,
    pub position: Vec3,
    /// Radians anticlockwise around z, as Blender's Z rotation.
    pub turn: f32,
    pub properties: Map<String, Value>,
}

#[derive(Debug)]
pub enum LevelError {
    Gltf(gltf::Error),
    /// Faces with no material, so nothing says how to draw them.
    NoMaterial {
        object: String,
    },
    /// Custom properties that are not a JSON object.
    Properties {
        owner: String,
        message: String,
    },
}

impl fmt::Display for LevelError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Gltf(error) => write!(formatter, "{error}"),
            Self::NoMaterial { object } => {
                write!(formatter, "object {object:?} has faces with no material")
            }
            Self::Properties { owner, message } => {
                write!(formatter, "custom properties of {owner}: {message}")
            }
        }
    }
}

impl std::error::Error for LevelError {}

impl From<gltf::Error> for LevelError {
    fn from(error: gltf::Error) -> Self {
        Self::Gltf(error)
    }
}

impl Level {
    pub fn load(path: &Path) -> Result<Self, LevelError> {
        let (document, buffers, _) = gltf::import(path)?;
        let Some(scene) = document.default_scene().or(document.scenes().next()) else {
            return Ok(Self::empty());
        };
        let scale = characters_per_metre(&scene)?;
        let mut level = Self {
            characters_per_metre: scale,
            ..Self::empty()
        };
        let mut nodes: Vec<(gltf::Node, Mat4)> =
            scene.nodes().map(|node| (node, Mat4::IDENTITY)).collect();
        while let Some((node, parent)) = nodes.pop() {
            let placed = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
            let world = Mat4::from_scale(Vec3::splat(scale)) * z_up_matrix() * placed;
            level.add_node(&node, world, &buffers)?;
            nodes.extend(node.children().map(|child| (child, placed)));
        }
        Ok(level)
    }

    fn empty() -> Self {
        Self {
            parts: Vec::new(),
            markers: Vec::new(),
            characters_per_metre: CHARACTERS_PER_METRE,
        }
    }

    /// The node's faces as parts, or the node as a marker if it has none.
    fn add_node(
        &mut self,
        node: &gltf::Node,
        world: Mat4,
        buffers: &[gltf::buffer::Data],
    ) -> Result<(), LevelError> {
        let name = node.name().unwrap_or("unnamed").to_owned();
        let Some(mesh) = node.mesh() else {
            if node.camera().is_none() {
                self.markers.push(marker(node, name, world)?);
            }
            return Ok(());
        };
        for primitive in mesh.primitives() {
            self.parts.push(part(&primitive, &name, world, buffers)?);
        }
        Ok(())
    }

    /// The parts whose material is called `material`.
    pub fn parts_named<'a>(
        &'a self,
        material: &'a str,
    ) -> impl Iterator<Item = &'a Part> {
        self.parts
            .iter()
            .filter(move |part| part.material == material)
    }

    pub fn marker(&self, name: &str) -> Option<&Marker> {
        self.markers.iter().find(|marker| marker.name == name)
    }
}

/// glTF is y-up and the world is z-up: a quarter turn around x.
fn z_up_matrix() -> Mat4 {
    Mat4::from_cols(
        z_up(Vec3::X).extend(0.0),
        z_up(Vec3::Y).extend(0.0),
        z_up(Vec3::Z).extend(0.0),
        glam::Vec4::W,
    )
}

fn characters_per_metre(scene: &gltf::Scene) -> Result<f32, LevelError> {
    let properties = properties(scene.extras(), "the scene")?;
    let scale = properties
        .get("characters_per_metre")
        .and_then(Value::as_f64);
    Ok(scale.map_or(CHARACTERS_PER_METRE, |scale| scale as f32))
}

fn marker(node: &gltf::Node, name: String, world: Mat4) -> Result<Marker, LevelError> {
    let properties = properties(node.extras(), &format!("empty {name:?}"))?;
    let heading = world.transform_vector3(Vec3::X);
    Ok(Marker {
        position: world.transform_point3(Vec3::ZERO),
        turn: heading.y.atan2(heading.x),
        name,
        properties,
    })
}

fn part(
    primitive: &gltf::Primitive,
    object: &str,
    world: Mat4,
    buffers: &[gltf::buffer::Data],
) -> Result<Part, LevelError> {
    let material = primitive.material();
    let Some(name) = material.name() else {
        return Err(LevelError::NoMaterial {
            object: object.to_owned(),
        });
    };
    let owner = format!("material {name:?} on {object:?}");
    let [red, green, blue, _] = material.pbr_metallic_roughness().base_color_factor();
    let triangles = read_corners(primitive, buffers)
        .iter()
        .map(|triangle| placed_triangle(triangle, world))
        .collect();
    Ok(Part {
        object: object.to_owned(),
        material: without_copy_number(name).to_owned(),
        properties: properties(material.extras(), &owner)?,
        colour: Vec3::new(red, green, blue),
        triangles,
    })
}

/// The triangle moved by `world`. A mirroring transform turns faces inside
/// out, so the winding is put back.
fn placed_triangle(triangle: &[Corner; 3], world: Mat4) -> [Vertex; 3] {
    let turn_normal = Mat3::from_mat4(world).inverse().transpose();
    let mut vertices = triangle.map(|corner| Vertex {
        position: world.transform_point3(corner.position),
        normal: corner.normal.map_or(Vec3::Z, |normal| {
            (turn_normal * normal).normalize_or(Vec3::Z)
        }),
        uv: corner.uv,
    });
    if world.determinant() < 0.0 {
        vertices.swap(1, 2);
    }
    if triangle[0].normal.is_none() {
        let [a, b, c] = vertices.map(|vertex| vertex.position);
        let normal = (b - a).cross(c - a).normalize_or(Vec3::Z);
        vertices
            .iter_mut()
            .for_each(|vertex| vertex.normal = normal);
    }
    vertices
}

/// Blender names a copied material `water.001`: it still means `water`.
fn without_copy_number(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((base, number))
            if number.len() == 3
                && number.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            base
        }
        _ => name,
    }
}

fn properties(
    extras: &gltf::json::Extras,
    owner: &str,
) -> Result<Map<String, Value>, LevelError> {
    let Some(raw) = extras else {
        return Ok(Map::new());
    };
    serde_json::from_str(raw.get()).map_err(|error| LevelError::Properties {
        owner: owner.to_owned(),
        message: error.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEADOW: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../game/assets/levels/meadow.glb"
    );

    fn positions(part: &Part) -> impl Iterator<Item = Vec3> + '_ {
        part.triangles
            .iter()
            .flatten()
            .map(|vertex| vertex.position)
    }

    #[test]
    fn the_meadow_loads_in_characters_with_z_up() {
        let level = Level::load(Path::new(MEADOW)).unwrap();
        let names = ["turf", "dirt", "water", "dragon_egg", "stone", "roof_tiles"];
        for name in names {
            assert!(level.parts_named(name).next().is_some(), "no {name}");
        }
        let ground = level.parts_named("turf").next().unwrap();
        let reach = positions(ground).map(|point| point.abs().max_element());
        assert!((reach.fold(0.0, f32::max) - 42.0).abs() < 1e-3);
        // The ground faces up, tilting a little on the hill.
        assert!(ground.triangles.iter().flatten().all(|v| v.normal.z > 0.9));
        let water = level.parts_named("water").next().unwrap();
        assert!(positions(water).all(|point| (point.z - 1.4).abs() < 1e-3));
        let egg = level.parts_named("dragon_egg").next().unwrap();
        assert_eq!(egg.object, "Egg");
        assert_eq!(egg.properties["kind"], "scales");
        let path = level.marker("Fox path").unwrap();
        assert_eq!(path.properties["radius"], 1.375);
        assert_eq!(level.marker("Flag").unwrap().properties["spawn"], "flag");
    }

    #[test]
    fn walls_face_out_of_the_hut() {
        let level = Level::load(Path::new(MEADOW)).unwrap();
        let walls = level.parts_named("stone").next().unwrap();
        let centre =
            positions(walls).sum::<Vec3>() / (walls.triangles.len() * 3) as f32;
        for triangle in &walls.triangles {
            let [a, b, c] = triangle.map(|vertex| vertex.position);
            let middle = (a + b + c) / 3.0;
            let facing = (b - a).cross(c - a);
            let out = (middle - centre).truncate();
            assert!(facing.truncate().dot(out) > 0.0, "{middle}");
        }
    }

    #[test]
    fn copies_keep_their_material_name() {
        assert_eq!(without_copy_number("water.001"), "water");
        assert_eq!(without_copy_number("water"), "water");
        assert_eq!(without_copy_number("v1.5"), "v1.5");
    }

    #[test]
    fn the_quarter_turn_takes_gltf_up_to_z() {
        let turned = z_up_matrix().transform_vector3(Vec3::Y);
        assert!(turned.distance(Vec3::Z) < 1e-6, "{turned}");
    }

    #[test]
    fn a_mirrored_triangle_still_faces_out() {
        let corner = |position: Vec3| Corner {
            position,
            normal: None,
            uv: glam::Vec2::ZERO,
            joints: [0; 4],
            weights: [1.0, 0.0, 0.0, 0.0],
        };
        let triangle = [Vec3::ZERO, Vec3::X, Vec3::Y].map(corner);
        let mirrored = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
        let placed = placed_triangle(&triangle, mirrored);
        assert!(
            placed[0].normal.distance(Vec3::Z) < 1e-6,
            "{}",
            placed[0].normal
        );
    }
}
