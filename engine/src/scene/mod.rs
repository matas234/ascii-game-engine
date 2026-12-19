//! What exists in a game: objects, lights, fields, swarms and the camera. Nothing
//! here touches the GPU.

mod animation;
mod burst;
mod camera;
mod field;
mod joint;
mod level;
mod light;
mod mirror;
mod model_store;
mod object;
mod physics;
mod registry;
mod swarm;
mod transform;
mod wind;
mod world;

pub use burst::{Burst, BurstId, BurstRule, Bursts, MOST_LIVE_BURSTS};
pub(crate) use burst::{LiveBurst, StoredBursts};
pub use camera::{Camera, Projection, View, ViewAxes};
pub use field::{
    Area, FIELD_CELLS, FieldId, FieldRule, Fields, MOST_FIELDS, Stamp, TooManyFields,
};
pub(crate) use field::{FieldKey, StoredField};
pub(crate) use joint::Skeletons;
pub use joint::{JointError, JointId};
pub use level::{Level, LevelId, LevelMemory, LevelView, PieceId};
pub use light::{Light, LightId, LightPlace, Sky};
pub(crate) use mirror::MirrorPlane;
pub use model_store::{ModelId, UnknownMaterial};
pub(crate) use model_store::{Models, StoredModel};
pub(crate) use object::Role;
pub use object::{Object, ObjectId};
pub(crate) use physics::Physics;
pub use physics::{
    Body, BodyError, Capsule, Crossing, Footing, RayHit, Region, Shape, Touch, Water,
    WaterId, Way, Zone, ZoneId,
};
pub(crate) use swarm::{PackedRoot, StoredSwarm};
pub use swarm::{Root, SwarmId, SwarmRule, Swarms};
pub use transform::Transform;
pub(crate) use transform::uniform_scale;
pub(crate) use wind::GustDrift;
pub use wind::Wind;
pub use world::World;
