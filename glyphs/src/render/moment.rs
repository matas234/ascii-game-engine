use bevy::asset::AssetId;
use bevy::mesh::Mesh;
use bevy::prelude::Transform;
use glam::{Affine3A, Vec3};

use crate::material::{MaterialIndex, Materials};
use crate::model::MeshLibrary;
use crate::picture::UiPicture;
use crate::scene::{
    Bursts, Fields, GlyphCamera, GlyphLight, GridRole, GustDrift, Sky, Swarms, Wind,
};

/// Everything the renderer needs to know to draw one frame.
pub(crate) struct Moment<'a> {
    pub camera: GlyphCamera,
    /// Seconds of game time.
    pub seconds: f32,
    pub gust_drift: GustDrift,
    pub sky: &'a Sky,
    pub wind: &'a Wind,
    pub materials: &'a Materials,
    pub meshes: &'a MeshLibrary,
    pub swarms: &'a Swarms,
    pub bursts: &'a Bursts,
    pub fields: &'a Fields,
    pub picture: &'a UiPicture,
    pub parts: Vec<PlacedPart>,
    pub skins: Vec<Skin>,
    pub lights: Vec<PlacedLight>,
}

/// One mesh of a thing that is drawn.
pub(crate) struct PlacedPart {
    pub mesh: AssetId<Mesh>,
    pub material: MaterialIndex,
    pub role: GridRole,
    /// The same for all parts of a thing. Stays with it as others come and go, because
    /// shaders pick characters by it.
    pub number: u32,
    /// Where the thing is in the world.
    pub thing: Transform,
    pub shape: PartShape,
}

pub(crate) enum PartShape {
    /// Takes points of the mesh to points of the thing.
    Rigid(Affine3A),
    Skinned(SkinIndex),
}

/// Numbers the skins of one moment.
#[derive(Clone, Copy)]
pub(crate) struct SkinIndex(pub usize);

/// For each joint, what takes points of the mesh to points of the thing.
pub(crate) struct Skin(pub Vec<Affine3A>);

pub(crate) struct PlacedLight {
    pub light: GlyphLight,
    pub position: Vec3,
}
