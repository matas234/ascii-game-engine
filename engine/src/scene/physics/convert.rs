//! Rapier uses another version of glam, so its vectors are other types than ours.

use glam::{Quat, Vec3};
use rapier3d::prelude::{Pose, Rotation, Vector};

use crate::scene::Transform;

pub(super) fn to_rapier(vector: Vec3) -> Vector {
    Vector::new(vector.x, vector.y, vector.z)
}

pub(super) fn from_rapier(vector: Vector) -> Vec3 {
    Vec3::new(vector.x, vector.y, vector.z)
}

pub(super) fn to_pose(transform: &Transform) -> Pose {
    let [x, y, z, w] = transform.rotation.to_array();
    Pose::from_parts(
        to_rapier(transform.position),
        Rotation::from_xyzw(x, y, z, w),
    )
}

pub(super) fn from_pose(pose: &Pose, scale: f32) -> Transform {
    let turn = pose.rotation;
    Transform {
        position: from_rapier(pose.translation),
        rotation: Quat::from_xyzw(turn.x, turn.y, turn.z, turn.w),
        scale,
    }
}
