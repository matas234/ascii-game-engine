//! What most games need: `use engine::prelude::*;`

pub use crate::app::{AppSettings, Input, KeyCode, MouseButton, Tick};
pub use crate::asset::{Level, Model};
pub use crate::glyph::CellSize;
pub use crate::material::{Look, Material, MaterialId, Outline, Shader};
pub use crate::scene::{
    Area, Body, Burst, BurstId, BurstRule, Camera, Capsule, Crossing, FieldId,
    FieldRule, Footing, JointId, Light, Object, ObjectId, Overlay, Projection, Region,
    Root, Shape, Stamp, SwarmRule, TextStyle, Transform, Water, Way, World, Zone,
    ZoneId,
};
pub use crate::{Game, Settings, shader};
pub use glam::{Quat, Vec2, Vec3, Vec4, vec2, vec3, vec4};
