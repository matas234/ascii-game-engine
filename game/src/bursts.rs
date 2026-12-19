//! Glyphs that fly off when something happens.

use engine::prelude::*;

/// Drops that jump out of water and fall back in.
#[derive(Settings)]
pub struct Splash {
    pub colour: Vec3,
    /// Height of the water, where the drops vanish.
    pub level: f32,
}

impl BurstRule for Splash {
    const SHADER: Shader = shader!("shaders/bursts/splash.wgsl");

    fn seconds(&self) -> f32 {
        0.9
    }

    fn size(&self) -> CellSize {
        CellSize::Small
    }
}

/// A low cloud that spreads, thins out and settles.
#[derive(Settings)]
pub struct Dust {
    pub colour: Vec3,
}

impl BurstRule for Dust {
    const SHADER: Shader = shader!("shaders/bursts/dust.wgsl");

    fn seconds(&self) -> f32 {
        0.8
    }

    fn size(&self) -> CellSize {
        CellSize::Small
    }
}

/// Hot bits of metal that shrink as they cool.
#[derive(Settings)]
pub struct Sparks {
    pub glow: f32,
}

impl BurstRule for Sparks {
    const SHADER: Shader = shader!("shaders/bursts/sparks.wgsl");

    fn seconds(&self) -> f32 {
        0.6
    }

    fn size(&self) -> CellSize {
        CellSize::Small
    }
}

/// What the hero kicks up.
pub struct Effects {
    dust: BurstId,
    sparks: BurstId,
}

impl Effects {
    pub fn add(world: &mut World) -> Self {
        let dust = Dust {
            colour: vec3(0.45, 0.36, 0.24),
        };
        Self {
            dust: world.bursts.add(dust),
            sparks: world.bursts.add(Sparks { glow: 1.5 }),
        }
    }

    pub fn puff_dust(&self, world: &mut World, feet: Vec3) {
        let puff = Burst {
            position: feet + Vec3::Z * 0.15,
            velocity: Vec3::Z * 0.4,
            spread: 4.0,
            count: 36,
        };
        world.bursts.set_off(self.dust, puff);
    }

    pub fn strike_sparks(&self, world: &mut World, position: Vec3) {
        let shower = Burst {
            position,
            velocity: Vec3::Z * 1.5,
            spread: 4.5,
            count: 40,
        };
        world.bursts.set_off(self.sparks, shower);
    }
}
