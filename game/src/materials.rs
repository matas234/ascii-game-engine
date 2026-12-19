//! Every surface of the courtyard, by the material names used in Blender.

use engine::prelude::*;

/// Stone laid in rows.
#[derive(Settings)]
pub struct Blocks {
    pub size: CellSize,
    /// Width and height of one block, in metres.
    pub block: Vec2,
}

impl Material for Blocks {
    const SHADER: Shader = shader!("shaders/materials/blocks.wgsl");

    fn look(&self) -> Look {
        Look::new(self.size).outlined(Outline::Creases)
    }
}

/// Shape and light only.
#[derive(Settings)]
pub struct Plain {
    pub size: CellSize,
    pub shine: f32,
    pub glow: f32,
}

impl Material for Plain {
    const SHADER: Shader = shader!("shaders/materials/plain.wgsl");

    fn look(&self) -> Look {
        Look::new(self.size).outlined(Outline::Silhouette)
    }
}

#[derive(Settings)]
pub struct Marble {
    /// How dark the veins are, 0 to 1.
    pub veins: f32,
}

impl Material for Marble {
    const SHADER: Shader = shader!("shaders/materials/marble.wgsl");

    fn look(&self) -> Look {
        Look::new(CellSize::Small).outlined(Outline::Creases)
    }
}

#[derive(Settings)]
pub struct Wood {
    /// Width of a plank in metres.
    pub plank: f32,
}

impl Material for Wood {
    const SHADER: Shader = shader!("shaders/materials/wood.wgsl");

    fn look(&self) -> Look {
        Look::new(CellSize::Small).outlined(Outline::Creases)
    }
}

#[derive(Settings)]
pub struct Foliage {
    /// How far leaves move in the wind.
    pub sway: f32,
}

impl Material for Foliage {
    const SHADER: Shader = shader!("shaders/materials/foliage.wgsl");
}

#[derive(Settings)]
pub struct Dirt {
    /// The share of glyphs that are pebbles.
    pub pebbles: f32,
}

impl Material for Dirt {
    const SHADER: Shader = shader!("shaders/materials/dirt.wgsl");
}

/// Ground that a swarm of grass grows on. The grass is all that shows.
#[derive(Settings)]
pub struct Turf {
    pub pebbles: f32,
}

impl Material for Turf {
    const SHADER: Shader = shader!("shaders/materials/dirt.wgsl");

    fn look(&self) -> Look {
        Look::default().bare()
    }
}

#[derive(Settings)]
pub struct Water {
    pub ripples: FieldId,
    /// How rough the water is when nothing touches it.
    pub swell: f32,
    pub sky: Vec3,
}

impl Material for Water {
    const SHADER: Shader = shader!("shaders/materials/water.wgsl");
}

#[derive(Settings)]
pub struct Mirror {
    /// Glints to a metre.
    pub glints: f32,
}

impl Material for Mirror {
    const SHADER: Shader = shader!("shaders/materials/mirror.wgsl");

    fn look(&self) -> Look {
        Look::default().mirror()
    }
}

#[derive(Settings)]
pub struct Cloth {
    /// How far the wind moves each metre of cloth.
    pub flutter: f32,
}

impl Material for Cloth {
    const SHADER: Shader = shader!("shaders/materials/cloth.wgsl");

    fn look(&self) -> Look {
        Look::new(CellSize::Small)
            .on_surface()
            .outlined(Outline::Silhouette)
    }
}

#[derive(Settings)]
pub struct Scales {
    /// Width of a scale in metres.
    pub size: f32,
    /// Colour that shows where the skin turns away.
    pub sheen: Vec3,
}

impl Material for Scales {
    const SHADER: Shader = shader!("shaders/materials/scales.wgsl");

    fn look(&self) -> Look {
        Look::new(CellSize::Small).outlined(Outline::Silhouette)
    }
}

#[derive(Settings)]
pub struct Flame {
    pub glow: f32,
}

impl Material for Flame {
    const SHADER: Shader = shader!("shaders/materials/flame.wgsl");

    fn look(&self) -> Look {
        Look::new(CellSize::Small)
    }
}

#[derive(Settings)]
pub struct StainedGlass {
    pub glow: f32,
}

impl Material for StainedGlass {
    const SHADER: Shader = shader!("shaders/materials/stained_glass.wgsl");
}

pub fn add_level_materials(world: &mut World, ripples: FieldId) {
    let blocks = |width, height| Blocks {
        size: CellSize::Regular,
        block: vec2(width, height),
    };
    let water = Water {
        ripples,
        swell: 0.12,
        sky: vec3(0.03, 0.07, 0.14),
    };
    let materials = &mut world.materials;
    materials.add("flagstone", blocks(1.3, 0.9));
    materials.add("masonry", blocks(0.9, 0.42));
    materials.add("marble", Marble { veins: 0.8 });
    materials.add("wood", Wood { plank: 0.3 });
    materials.add("turf", Turf { pebbles: 0.0 });
    materials.add("dirt", Dirt { pebbles: 0.06 });
    materials.add("foliage", Foliage { sway: 1.0 });
    materials.add("mirror", Mirror { glints: 0.8 });
    materials.add("drape", Cloth { flutter: 0.05 });
    materials.add("stained_glass", StainedGlass { glow: 0.5 });
    materials.add("iron", METAL);
    materials.add("water", water);
}

pub fn add_knight_materials(world: &mut World) {
    let materials = &mut world.materials;
    materials.add("steel", METAL);
    materials.add("sword", METAL);
    materials.add("leather", MATTE);
    materials.add("cloth", MATTE);
    materials.add("torch", MATTE);
    materials.add("cape", Cloth { flutter: 0.03 });
    materials.add("flame", Flame { glow: 1.2 });
}

pub fn add_dragon_materials(world: &mut World) {
    let scales = |size| Scales {
        size,
        sheen: vec3(0.5, 0.15, 0.05),
    };
    let materials = &mut world.materials;
    materials.add("scales", scales(0.28));
    materials.add("belly", scales(0.5));
    materials.add("membrane", Cloth { flutter: 0.0 });
    materials.add("horn", MATTE);
    materials.add("eye", Plain { glow: 2.0, ..MATTE });
}

const MATTE: Plain = Plain {
    size: CellSize::Small,
    shine: 0.0,
    glow: 0.0,
};

const METAL: Plain = Plain {
    shine: 2.0,
    ..MATTE
};
