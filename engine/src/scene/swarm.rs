use std::sync::Arc;

use glam::{Vec2, Vec3};
use slotmap::SlotMap;

use crate::asset::{Model, Vertex};
use crate::glyph::CellSize;
use crate::material::{Settings, Shader};
use crate::scene::Transform;

slotmap::new_key_type! {
    /// Names a swarm in a world.
    pub struct SwarmId;
}

/// Free glyphs, each placed by WGSL from its root, its seed and the time: grass,
/// fireflies, rain. The WGSL has two functions:
/// - `place(root: Root, settings: Settings) -> vec3f` says where the glyph is, and
/// - `glyph(mote: Mote, settings: Settings) -> Glyph` says what it looks like. It
///   runs only for glyphs that can be seen.
pub trait SwarmRule: Settings + Send + 'static {
    const SHADER: Shader;

    fn size(&self) -> CellSize {
        CellSize::default()
    }
}

/// Where a swarm's glyph grows from or hovers around.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Root {
    pub position: Vec3,
    pub normal: Vec3,
    pub colour: Vec3,
}

pub(crate) struct StoredSwarm {
    pub roots: Arc<[Root]>,
    pub shader: Shader,
    pub settings_wgsl: String,
    pub settings: Vec<u32>,
    pub size: CellSize,
}

#[derive(Default)]
pub struct Swarms {
    swarms: SlotMap<SwarmId, StoredSwarm>,
}

impl Swarms {
    pub fn add<R: SwarmRule>(&mut self, roots: Vec<Root>, rule: R) -> SwarmId {
        let mut settings = Vec::with_capacity(R::WORDS);
        rule.write(&mut settings);
        self.swarms.insert(StoredSwarm {
            roots: Arc::from(roots),
            shader: R::SHADER,
            settings_wgsl: R::wgsl(),
            settings,
            size: rule.size(),
        })
    }

    pub fn remove(&mut self, id: SwarmId) {
        self.swarms.remove(id);
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (SwarmId, &StoredSwarm)> {
        self.swarms.iter()
    }
}

/// Repeatable random numbers from 0 to 1 (the splitmix64 generator).
struct Random(u64);

impl Random {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn next_vec3(&mut self) -> Vec3 {
        Vec3::new(self.next(), self.next(), self.next())
    }
}

impl Root {
    /// Roots spread evenly at random through a box.
    pub fn in_box(lowest: Vec3, highest: Vec3, count: usize, seed: u64) -> Vec<Self> {
        let mut random = Random(seed);
        (0..count)
            .map(|_| Self {
                position: lowest + random.next_vec3() * (highest - lowest),
                normal: Vec3::Z,
                colour: Vec3::ONE,
            })
            .collect()
    }

    /// Roots spread over the faces of a model that use `material`.
    pub fn on_model(
        model: &Model,
        material: &str,
        transform: &Transform,
        per_square_metre: f32,
        seed: u64,
    ) -> Vec<Self> {
        let mut random = Random(seed);
        let matrix = transform.matrix();
        let in_world = |mut vertex: Vertex| {
            vertex.position = matrix.transform_point3(vertex.position);
            vertex.normal = transform.rotation * vertex.normal;
            vertex
        };
        model
            .parts()
            .iter()
            .filter(|part| part.material == material)
            .flat_map(|part| part.triangles())
            .flat_map(|triangle| {
                on_triangle(triangle.map(in_world), per_square_metre, &mut random)
            })
            .collect()
    }
}

fn on_triangle(
    [a, b, c]: [Vertex; 3],
    per_square_metre: f32,
    random: &mut Random,
) -> Vec<Root> {
    let across = b.position - a.position;
    let down = c.position - a.position;
    let expected = across.cross(down).length() / 2.0 * per_square_metre;
    // A small triangle expects less than one root, so chance decides.
    let count = (expected + random.next()) as usize;
    let mut weights = || {
        let point = Vec2::new(random.next(), random.next());
        // Folds the far half of the square back onto the triangle.
        if point.element_sum() > 1.0 {
            Vec2::ONE - point
        } else {
            point
        }
    };
    (0..count)
        .map(|_| weights())
        .map(|at| {
            let mix = |a: Vec3, b: Vec3, c: Vec3| a + (b - a) * at.x + (c - a) * at.y;
            Root {
                position: mix(a.position, b.position, c.position),
                normal: mix(a.normal, b.normal, c.normal).normalize_or(Vec3::Z),
                colour: mix(a.colour, b.colour, c.colour),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roots_fill_their_box_evenly() {
        let roots = Root::in_box(Vec3::ZERO, Vec3::splat(2.0), 4000, 1);
        let mean = roots.iter().map(|root| root.position).sum::<Vec3>() / 4000.0;
        assert!((mean - Vec3::ONE).length() < 0.05, "{mean}");
    }

    #[test]
    fn small_triangles_get_the_right_number_of_roots_on_average() {
        let corner = |x, y| Vertex {
            position: Vec3::new(x, y, 0.0),
            normal: Vec3::Z,
            ..Vertex::default()
        };
        let triangle = [corner(0.0, 0.0), corner(0.1, 0.0), corner(0.0, 0.1)];
        let mut random = Random(7);
        let count: usize = (0..10_000)
            .map(|_| on_triangle(triangle, 40.0, &mut random).len())
            .sum();
        assert!((1800..2200).contains(&count), "{count}, expected 2000");
    }
}
