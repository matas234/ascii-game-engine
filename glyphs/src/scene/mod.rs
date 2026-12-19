//! What surrounds the models: the camera, lights, wind, swarms, bursts and fields.

mod burst;
mod camera;
mod field;
mod grid_role;
mod light;
mod mirror;
mod swarm;
mod wind;

pub use burst::{Burst, BurstId, BurstRule, Bursts, MOST_LIVE_BURSTS};
pub(crate) use burst::{LiveBurst, StoredBursts};
pub use camera::{GlyphCamera, GlyphProjection, View, ViewAxes};
pub use field::{
    Area, FIELD_CELLS, FieldId, FieldRule, Fields, MOST_FIELDS, Stamp, TooManyFields,
};
pub(crate) use field::{FieldKey, StoredField};
pub use grid_role::{GridRole, PreviousTransform};
pub use light::{GlyphLight, Sky};
pub(crate) use mirror::MirrorPlane;
pub use swarm::{GlyphSwarm, Root, SwarmId, SwarmRule, Swarms};
pub(crate) use swarm::{PackedRoot, StoredSwarm};
pub(crate) use wind::GustDrift;
pub use wind::Wind;
