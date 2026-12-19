//! What most games need: `use engine::prelude::*;`

pub use crate::app::{AppSettings, Input, KeyCode, MouseButton, Tick};
pub use crate::asset::{Marker, Model};
pub use crate::glyph::CellSize;
pub use crate::material::{Look, Material, MaterialId, Outline, Shader};
pub use crate::scene::{
    Area, Body, Burst, BurstId, BurstRule, Camera, Capsule, Crossing, FieldId,
    FieldRule, Footing, JointId, Level, LevelId, LevelMemory, Light, Object, ObjectId,
    Projection, Region, Root, Shape, Stamp, SwarmRule, Transform, Water, Way, Wind,
    World, Zone, ZoneId,
};
pub use crate::ui::{
    Align, Anchor, Backdrop, Contents, Frame, Ink, Length, Meter, Panel, Portrait,
    Sketch, Stack, Text, Theme, Touch, Ui,
};
pub use crate::{Game, Loading, Settings, shader};
pub use glam::{Quat, Vec2, Vec3, Vec4, vec2, vec3, vec4};
