//! Models, skeletons and levels, loaded from Blender or glTF files.

mod model;
mod rig;

pub use model::{Model, ModelError, Part, Vertex};
pub use rig::{Clip, ClipId, Joint, JointPose, Key, Rig, RigError, Track};
