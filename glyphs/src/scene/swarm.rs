use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use bevy::prelude::Resource;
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
}
