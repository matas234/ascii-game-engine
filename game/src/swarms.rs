//! Glyphs that leave the character grid.

use engine::prelude::*;

#[derive(Settings)]
pub struct Grass {
    pub trampling: FieldId,
    pub sway: FieldId,
    /// Most metres from the root to the tip of a blade.
    pub height: f32,
    pub fresh: Vec3,
    pub faded: Vec3,
    /// Pixels to a metre below which blades stop thinning out.
    pub sparse_zoom: f32,
    /// Pixels to a metre at which every blade shows.
    pub full_zoom: f32,
}

impl SwarmRule for Grass {
    const SHADER: Shader = shader!("shaders/swarms/grass.wgsl");
}

/// Blossoms over the grass. Each flower takes three roots in one place, see
/// `Flowers::roots`.
#[derive(Settings)]
pub struct Flowers {
    pub trampling: FieldId,
    pub sway: FieldId,
    pub colour: Vec3,
    /// Metres from the ground to the blossom.
    pub height: f32,
    /// The share of flowers that are three glyphs wide.
    pub wide: f32,
    /// Pixels to a metre below which flowers shrink.
    pub sparse_zoom: f32,
}

impl Flowers {
    pub fn roots(places: Vec<Root>) -> Vec<Root> {
        places.into_iter().flat_map(|place| [place; 3]).collect()
    }
}

impl SwarmRule for Flowers {
    const SHADER: Shader = shader!("shaders/swarms/flowers.wgsl");
}

#[derive(Settings)]
pub struct Fireflies {
    pub colour: Vec3,
    /// How far each one strays, in metres.
    pub roam: f32,
}

impl SwarmRule for Fireflies {
    const SHADER: Shader = shader!("shaders/swarms/fireflies.wgsl");
}

#[derive(Settings)]
pub struct Embers {
    /// How high they rise, in metres.
    pub height: f32,
}

impl SwarmRule for Embers {
    const SHADER: Shader = shader!("shaders/swarms/embers.wgsl");

    fn size(&self) -> CellSize {
        CellSize::Small
    }
}
