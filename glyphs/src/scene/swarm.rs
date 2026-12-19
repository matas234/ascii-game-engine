use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::prelude::{Component, Resource};
use slotmap::SlotMap;

use crate::glyph::CellSize;
use crate::material::{GlyphShader, Settings};

slotmap::new_key_type! {
    /// Names a swarm.
    pub struct SwarmId;
}

/// Free glyphs, each placed by WGSL from its root, its seed and the time: grass,
/// fireflies, rain. The WGSL has two functions:
/// - `place(root: Root, settings: Settings) -> vec3f` says where the glyph is, and
/// - `glyph(mote: Mote, settings: Settings) -> Glyph` says what it looks like. It
///   runs only for glyphs that can be seen.
pub trait SwarmRule: Settings + Send + Sync + 'static {
    const SHADER: GlyphShader;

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

#[derive(Clone)]
pub(crate) struct StoredSwarm {
    pub roots: Arc<[PackedRoot]>,
    /// Where the roots count from.
    pub place: Vec3,
    pub shader: GlyphShader,
    pub settings_wgsl: String,
    pub settings: Vec<u32>,
    pub size: CellSize,
}

/// A root as shaders read it: `StoredRoot` in `shaders/swarm.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct PackedRoot {
    position: Vec3,
    colour: [u8; 4],
    normal: Vec3,
    padding: u32,
}

impl PackedRoot {
    fn new(root: &Root) -> Self {
        let colour = (root.colour.clamp(Vec3::ZERO, Vec3::ONE) * 255.0).round();
        Self {
            position: root.position,
            colour: [colour.x as u8, colour.y as u8, colour.z as u8, 255],
            normal: root.normal,
            padding: 0,
        }
    }
}

impl StoredSwarm {
    pub fn new<R: SwarmRule>(place: Vec3, roots: &[Root], rule: &R) -> Self {
        let mut settings = Vec::with_capacity(R::WORDS);
        rule.write(&mut settings);
        Self {
            roots: roots.iter().map(PackedRoot::new).collect(),
            place,
            shader: R::SHADER,
            settings_wgsl: R::wgsl(),
            settings,
            size: rule.size(),
        }
    }
}

#[derive(Default, Resource)]
pub struct Swarms {
    swarms: SlotMap<SwarmId, StoredSwarm>,
}

impl Swarms {
    pub fn add<R: SwarmRule>(&mut self, roots: Vec<Root>, rule: R) -> SwarmId {
        self.add_at(Vec3::ZERO, roots, rule)
    }

    /// Counts the roots from `place`, which keeps them exact far from the origin.
    pub fn add_at<R: SwarmRule>(
        &mut self,
        place: Vec3,
        roots: Vec<Root>,
        rule: R,
    ) -> SwarmId {
        self.swarms.insert(StoredSwarm::new(place, &roots, &rule))
    }

    pub fn remove(&mut self, id: SwarmId) {
        self.swarms.remove(id);
    }

    pub(crate) fn contains(&self, id: SwarmId) -> bool {
        self.swarms.contains_key(id)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (SwarmId, &StoredSwarm)> {
        self.swarms.iter()
    }
}

/// Ties a swarm to an entity, such as one below a level, and removes it with the entity.
#[derive(Component, Debug)]
#[component(immutable, on_remove = remove_swarm)]
pub struct GlyphSwarm(pub SwarmId);

fn remove_swarm(mut world: DeferredWorld, context: HookContext) {
    let Some(&GlyphSwarm(id)) = world.get(context.entity) else {
        return;
    };
    if let Some(mut swarms) = world.get_resource_mut::<Swarms>() {
        swarms.remove(id);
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

    /// How far along two sides of a triangle a point is.
    fn next_in_triangle(&mut self) -> Vec2 {
        let point = Vec2::new(self.next(), self.next());
        // Folds the far half of the square back onto the triangle.
        if point.element_sum() > 1.0 {
            Vec2::ONE - point
        } else {
            point
        }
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

    /// Roots spread evenly at random over triangles, between the roots at their corners.
    pub(crate) fn on_triangles(
        triangles: impl Iterator<Item = [Self; 3]>,
        per_square_metre: f32,
        seed: u64,
    ) -> Vec<Self> {
        let mut random = Random(seed);
        triangles
            .flat_map(|corners| on_triangle(corners, per_square_metre, &mut random))
            .collect()
    }
}

fn on_triangle(
    [a, b, c]: [Root; 3],
    per_square_metre: f32,
    random: &mut Random,
) -> Vec<Root> {
    let across = b.position - a.position;
    let down = c.position - a.position;
    let expected = across.cross(down).length() / 2.0 * per_square_metre;
    // A small triangle expects less than one root, so chance decides.
    let count = (expected + random.next()) as usize;
    (0..count)
        .map(|_| {
            let at = random.next_in_triangle();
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
        let corner = |x, y| Root {
            position: Vec3::new(x, y, 0.0),
            normal: Vec3::Z,
            colour: Vec3::ONE,
        };
        let triangle = [corner(0.0, 0.0), corner(0.1, 0.0), corner(0.0, 0.1)];
        let triangles = std::iter::repeat_n(triangle, 10_000);
        let count = Root::on_triangles(triangles, 40.0, 7).len();
        assert!((1800..2200).contains(&count), "{count}, expected 2000");
    }

    #[test]
    fn a_swarm_goes_with_its_entity() {
        #[derive(crate::Settings)]
        struct Moss;

        impl SwarmRule for Moss {
            const SHADER: GlyphShader = crate::shader!("tests/shaders/spark.wgsl");
        }

        let mut world = bevy::prelude::World::new();
        let mut swarms = Swarms::default();
        let id = swarms.add(Vec::new(), Moss);
        world.insert_resource(swarms);
        let entity = world.spawn(GlyphSwarm(id)).id();
        world.despawn(entity);
        assert!(!world.resource::<Swarms>().contains(id));
    }
}
