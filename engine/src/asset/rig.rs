use glam::{Affine3A, Mat4, Quat, Vec3};

/// A skeleton and the animations made for it.
#[derive(Clone, Debug)]
pub struct Rig {
    joints: Vec<Joint>,
    clips: Vec<Clip>,
}

#[derive(Clone, Debug)]
pub struct Joint {
    pub name: String,
    /// An earlier joint in the list.
    pub parent: Option<usize>,
    /// Takes a model-space point into the joint's space at rest.
    pub inverse_bind: Mat4,
    pub rest: JointPose,
}

/// A joint's place relative to its parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointPose {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

/// A looping animation.
#[derive(Clone, Debug)]
pub struct Clip {
    pub name: String,
    pub seconds: f32,
    pub tracks: Vec<Track>,
}

/// One joint's movement over a clip. An empty channel keeps the rest pose.
#[derive(Clone, Debug, Default)]
pub struct Track {
    pub joint: usize,
    pub translations: Vec<Key<Vec3>>,
    pub rotations: Vec<Key<Quat>>,
    pub scales: Vec<Key<Vec3>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Key<T> {
    pub seconds: f32,
    pub value: T,
}

/// Names one clip of the rig it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClipId(usize);

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum RigError {
    #[error("joint `{joint}` comes before its parent")]
    ParentAfterChild { joint: String },
    #[error("clip `{clip}` moves a joint the rig does not have")]
    UnknownJoint { clip: String },
}
