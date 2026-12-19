use std::sync::Mutex;

use rapier3d::prelude::{
    Collider, ColliderSet, CollisionEvent, ContactPair, EventHandler, Real,
    RigidBodySet, SoftBodySet, SoftBodyTearEvent,
};
use slotmap::{Key, KeyData};

use crate::scene::ObjectId;

/// Two objects that began to touch. At least one of them is a moving body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Touch {
    pub objects: [ObjectId; 2],
}

impl Touch {
    /// What `object` touched, if it took part.
    pub fn other(&self, object: ObjectId) -> Option<ObjectId> {
        match self.objects {
            [first, second] if first == object => Some(second),
            [first, second] if second == object => Some(first),
            _ => None,
        }
    }
}

pub(super) fn tag_of(object: ObjectId) -> u128 {
    object.data().as_ffi().into()
}

pub(super) fn object_of(collider: &Collider) -> ObjectId {
    KeyData::from_ffi(collider.user_data as u64).into()
}

/// Collects touches while physics steps, possibly from several threads.
#[derive(Default)]
pub(super) struct TouchCollector(Mutex<Vec<Touch>>);

impl TouchCollector {
    pub fn finish(self) -> Vec<Touch> {
        self.0.into_inner().unwrap_or_default()
    }
}

impl EventHandler for TouchCollector {
    fn handle_collision_event(
        &self,
        _: &RigidBodySet,
        colliders: &ColliderSet,
        event: CollisionEvent,
        _: Option<&ContactPair>,
    ) {
        let CollisionEvent::Started(first, second, _) = event else {
            return;
        };
        let object = |handle| colliders.get(handle).map(object_of);
        let (Some(first), Some(second)) = (object(first), object(second)) else {
            return;
        };
        if let Ok(mut touches) = self.0.lock() {
            touches.push(Touch {
                objects: [first, second],
            });
        }
    }

    fn handle_contact_force_event(
        &self,
        _: Real,
        _: &RigidBodySet,
        _: &ColliderSet,
        _: &ContactPair,
        _: Real,
    ) {
    }

    fn handle_soft_body_tear_event(&self, _: &SoftBodySet, _: &SoftBodyTearEvent) {}
}
