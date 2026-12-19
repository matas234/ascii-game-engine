//! Where the joints of animated objects are. Lights, hit shapes and the renderer share
//! this, so they agree with what is on screen.

use glam::Affine3A;
use slotmap::SlotMap;

use super::{Models, Object, ObjectId};
use crate::asset::{JointPose, Rig};

/// Names one joint of an object, such as a hand. See `World::joint`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JointId {
    pub(crate) object: ObjectId,
    index: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum JointError {
    #[error("the object is not in the world")]
    UnknownObject,
    #[error("the object's model has no joint called `{name}`")]
    UnknownJoint { name: String },
}

/// The parts of a world that place joints.
#[derive(Clone, Copy)]
pub(crate) struct Skeletons<'a> {
    pub objects: &'a SlotMap<ObjectId, Object>,
    pub models: &'a Models,
}

impl Skeletons<'_> {
    pub fn find(self, object: ObjectId, name: &str) -> Result<JointId, JointError> {
        let found = self.objects.get(object).ok_or(JointError::UnknownObject)?;
        let stored = self.models.get(found.model);
        let rig = stored.and_then(|stored| stored.model.rig());
        let index = rig.and_then(|rig| rig.joint(name));
        let index = index.ok_or_else(|| JointError::UnknownJoint {
            name: name.to_owned(),
        })?;
        Ok(JointId { object, index })
    }

    /// From the joint to the world, `amount` of the way from the last update to this one.
    pub fn matrix(self, joint: JointId, amount: f32) -> Option<Affine3A> {
        let object = self.objects.get(joint.object)?;
        let rig = self.models.get(object.model)?.model.rig()?;
        let in_model = rig.model_transforms(&object.pose(rig, amount));
        Some(object.between(amount).matrix() * *in_model.get(joint.index)?)
    }
}

impl Object {
    /// The skeleton `amount` of the way from the last update to this one.
    pub(crate) fn pose(&self, rig: &Rig, amount: f32) -> Vec<JointPose> {
        match &self.animation {
            Some(animation) => animation.pose(rig, amount),
            None => rig.rest_pose(),
        }
    }
}
