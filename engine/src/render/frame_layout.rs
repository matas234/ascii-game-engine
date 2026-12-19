//! The structs shared with `shaders/frame.wgsl`, byte for byte.

use bytemuck::{Pod, Zeroable};
use glam::{Affine3A, Mat4, Vec2, Vec3};

use crate::scene::{GustDrift, Wind};

pub(crate) const MOST_MIRRORS: usize = 4;
pub(crate) const MOST_FIELD_AREAS: usize = 16;
/// Marks an item that no skeleton moves.
pub(crate) const NO_JOINTS: u32 = u32::MAX;

/// `origin` is what local points count from. The matrices, the eye, the mirrors and the
/// items take and give those, and everything else is in the world.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct FrameUniform {
    pub view_projection: Mat4,
    pub inverse_view_projection: Mat4,
    pub shadow_projection: Mat4,
    pub right: Vec3,
    pub seconds: f32,
    pub up: Vec3,
    pub pixels_per_metre: f32,
    pub forward: Vec3,
    pub depth_per_metre: f32,
    pub eye: Vec3,
    pub light_count: u32,
    pub sun_direction: Vec3,
    pub glyph_capacity: u32,
    pub sun_colour: Vec3,
    pub anchor_capacity: u32,
    pub ambient: Vec3,
    pub shadow_texel: f32,
    pub ground_ambient: Vec3,
    pub orthographic: u32,
    pub size: [u32; 2],
    pub padding: [u32; 2],
    pub origin: Vec3,
    pub more_padding: u32,
    pub wind: WindRecord,
    pub mirror_planes: [[f32; 4]; MOST_MIRRORS],
    pub field_areas: [[f32; 4]; MOST_FIELD_AREAS],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct WindRecord {
    towards: Vec2,
    strength: f32,
    gusts: f32,
    volatility: f32,
    gusts_per_metre: f32,
    travelled: f32,
    changed: f32,
}

impl WindRecord {
    pub fn new(wind: &Wind, drift: GustDrift) -> Self {
        Self {
            towards: wind.towards(),
            strength: wind.strength.max(0.0),
            gusts: wind.gusts.clamp(0.0, 1.0),
            volatility: wind.volatility.clamp(0.0, 1.0),
            gusts_per_metre: wind.gusts_per_metre(),
            travelled: drift.travelled,
            changed: drift.changed,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct ItemRecord {
    pub rows: [[f32; 4]; 3],
    pub grid_origin: [i32; 2],
    pub material: u32,
    pub first_joint: u32,
    pub object: u32,
    pub mirror: u32,
    /// 0 unless this is in a portrait.
    pub portrait_metre: f32,
    pub texture: u32,
    pub nudge: Vec2,
    pub padding: [u32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct MaterialRecord {
    pub cell: [u32; 2],
    pub kind: u32,
    pub settings: u32,
    pub layout: u32,
    pub outline: u32,
    pub size: u32,
    pub is_mirror: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct LightRecord {
    pub position: Vec3,
    pub radius: f32,
    pub colour: Vec3,
    pub casts_shadows: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct JointRecord {
    pub rows: [[f32; 4]; 3],
}

/// The top three rows of a matrix. The fourth is always (0, 0, 0, 1).
pub(crate) fn rows(matrix: &Affine3A) -> [[f32; 4]; 3] {
    let transposed = Mat4::from(*matrix).transpose();
    [transposed.x_axis, transposed.y_axis, transposed.z_axis].map(|row| row.to_array())
}
