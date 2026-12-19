//! Every surface of the courtyard, by the material names used in Blender.

use bevy::prelude::*;
use glyphs::prelude::*;
use glyphs::scene::FieldId;

/// Stone laid in rows.
#[derive(Settings)]
pub struct Blocks {
    pub size: CellSize,
    /// Width and height of one block, in metres.
    pub block: Vec2,
    /// Multiplies the colour from Blender.
    pub brightness: f32,
}

impl Material for Blocks {
    const SHADER: GlyphShader = shader!("shaders/materials/blocks.wgsl");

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
    const SHADER: GlyphShader = shader!("shaders/materials/plain.wgsl");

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
    const SHADER: GlyphShader = shader!("shaders/materials/marble.wgsl");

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
    const SHADER: GlyphShader = shader!("shaders/materials/wood.wgsl");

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
    const SHADER: GlyphShader = shader!("shaders/materials/foliage.wgsl");
}

#[derive(Settings)]
pub struct Dirt {
    /// The share of glyphs that are pebbles.
    pub pebbles: f32,
}

impl Material for Dirt {
    const SHADER: GlyphShader = shader!("shaders/materials/dirt.wgsl");
}

/// The ground under the grass, whose blades are a swarm.
#[derive(Settings)]
pub struct Turf {
    /// Colour of dry patches.
    pub dry: Vec3,
    pub moss: Vec3,
    /// How much of the ground has moss on it, 0 to 1.
    pub spread: f32,
    /// The share of the other cells that hold a crumb of earth.
    pub crumbs: f32,
}

impl Material for Turf {
    const SHADER: GlyphShader = shader!("shaders/materials/turf.wgsl");
}

#[derive(Settings)]
pub struct Water {
    pub ripples: FieldId,
    /// How rough the water is when nothing touches it.
    pub swell: f32,
    /// How strongly the height of a wave shows.
    pub crests: f32,
    pub foam: Vec3,
    pub sky: Vec3,
    /// The middle of the water, on the ground.
    pub middle: Vec2,
    /// Where the moon shows, from the middle of the water.
    pub moon: Vec2,
}

impl Material for Water {
    const SHADER: GlyphShader = shader!("shaders/materials/water.wgsl");
}

#[derive(Settings)]
pub struct Mirror {
    /// Glints to a metre.
    pub glints: f32,
}

impl Material for Mirror {
    const SHADER: GlyphShader = shader!("shaders/materials/mirror.wgsl");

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
    const SHADER: GlyphShader = shader!("shaders/materials/cloth.wgsl");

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
    /// Multiplies the colour from Blender.
    pub brightness: f32,
    /// Colour that shows where the skin turns away.
    pub sheen: Vec3,
}

impl Material for Scales {
    const SHADER: GlyphShader = shader!("shaders/materials/scales.wgsl");

    fn look(&self) -> Look {
        Look::new(CellSize::Small).outlined(Outline::Silhouette)
    }
}

/// Strands that lie along the body, coloured by the model's texture.
#[derive(Settings)]
pub struct Fur {
    /// Multiplies the colour from the texture.
    pub brightness: f32,
}

impl Material for Fur {
    const SHADER: GlyphShader = shader!("shaders/materials/fur.wgsl");

    fn look(&self) -> Look {
        Look::new(CellSize::Small).outlined(Outline::Silhouette)
    }
}

#[derive(Settings)]
pub struct Flame {
    pub glow: f32,
}

impl Material for Flame {
    const SHADER: GlyphShader = shader!("shaders/materials/flame.wgsl");

    fn look(&self) -> Look {
        Look::new(CellSize::Small)
    }
}

#[derive(Settings)]
pub struct StainedGlass {
    pub glow: f32,
}

impl Material for StainedGlass {
    const SHADER: GlyphShader = shader!("shaders/materials/stained_glass.wgsl");
}

/// Adds those of everything that ever comes into the world.
pub fn add_all(app: &mut App, ripples: FieldId) {
    add_level_materials(app, ripples);
    add_knight_materials(app);
    add_dragon_materials(app);
    add_fox_materials(app);
}

fn add_level_materials(app: &mut App, ripples: FieldId) {
    let blocks = |width, height, brightness| Blocks {
        size: CellSize::Regular,
        block: vec2(width, height),
        brightness,
    };
    let water = Water {
        ripples,
        swell: 0.12,
        crests: 14.0,
        foam: vec3(0.4, 0.6, 0.75),
        sky: vec3(0.03, 0.07, 0.14),
        middle: vec2(-4.0, 1.0),
        moon: vec2(0.1, 0.15),
    };
    let turf = Turf {
        dry: vec3(0.22, 0.2, 0.05),
        moss: vec3(0.17, 0.25, 0.2),
        spread: 0.45,
        crumbs: 0.15,
    };
    app.add_glyph_material("flagstone", blocks(1.7, 1.2, 1.3))
        .add_glyph_material("masonry", blocks(1.2, 0.6, 2.6))
        .add_glyph_material("marble", Marble { veins: 0.8 })
        .add_glyph_material("wood", Wood { plank: 0.3 })
        .add_glyph_material("turf", turf)
        .add_glyph_material("dirt", Dirt { pebbles: 0.06 })
        .add_glyph_material("foliage", Foliage { sway: 1.0 })
        .add_glyph_material("mirror", Mirror { glints: 0.8 })
        .add_glyph_material("drape", Cloth { flutter: 0.05 })
        .add_glyph_material("stained_glass", StainedGlass { glow: 0.5 })
        .add_glyph_material("iron", METAL)
        .add_glyph_material("water", water);
}

fn add_knight_materials(app: &mut App) {
    app.add_glyph_material("steel", METAL)
        .add_glyph_material("sword", METAL)
        .add_glyph_material("leather", MATTE)
        .add_glyph_material("cloth", MATTE)
        .add_glyph_material("torch", MATTE)
        .add_glyph_material("cape", Cloth { flutter: 0.03 })
        .add_glyph_material("flame", Flame { glow: 1.2 });
}

fn add_dragon_materials(app: &mut App) {
    let scales = |size| Scales {
        size,
        brightness: 2.5,
        sheen: vec3(0.5, 0.15, 0.05),
    };
    app.add_glyph_material("scales", scales(0.28))
        .add_glyph_material("belly", scales(0.5))
        .add_glyph_material("membrane", Cloth { flutter: 0.0 })
        .add_glyph_material("horn", MATTE)
        .add_glyph_material("eye", Plain { glow: 2.0, ..MATTE });
}

fn add_fox_materials(app: &mut App) {
    app.add_glyph_material("fox_material", Fur { brightness: 2.0 });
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
