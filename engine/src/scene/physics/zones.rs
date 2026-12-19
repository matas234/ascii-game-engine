use std::collections::BTreeSet;

use glam::{Affine3A, Vec3};
use rapier3d::prelude::{PhysicsWorld, QueryFilter, SharedShape};

use super::convert::to_pose;
use super::touches::object_of;
use crate::asset::{Marker, PropertyError};
use crate::scene::registry::Registry;
use crate::scene::{JointId, ObjectId, Skeletons, Transform};

slotmap::new_key_type! {
    /// Names a zone in a world.
    pub struct ZoneId;
}

/// A region that stops nothing but notices the characters and moving bodies in it: a
/// room, a pressure plate, or the blade of a sword.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    place: ZonePlace,
    /// Where the region's middle is, along the axes of the place.
    shift: Vec3,
    region: Region,
    notices_solids: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ZonePlace {
    At(Transform),
    Joint(JointId),
}

/// The shape of a zone, around its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Region {
    /// `size` is the whole width, depth and height.
    Box {
        size: Vec3,
    },
    Ball {
        radius: f32,
    },
}

/// An object went into a zone or out of it. One that is despawned goes out too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crossing {
    pub zone: ZoneId,
    pub object: ObjectId,
    pub way: Way,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    In,
    Out,
}

impl Zone {
    pub fn at(transform: Transform, region: Region) -> Self {
        Self::placed(ZonePlace::At(transform), region)
    }

    /// Moves with a joint as the object's animation plays, such as a blade or a jaw. It
    /// does not notice the object itself.
    pub fn on_joint(joint: JointId, region: Region) -> Self {
        Self::placed(ZonePlace::Joint(joint), region)
    }

    fn placed(place: ZonePlace, region: Region) -> Self {
        Self {
            place,
            shift: Vec3::ZERO,
            region,
            notices_solids: false,
        }
    }

    /// One on a joint stays there.
    pub(crate) fn moved(self, by: Vec3) -> Self {
        let place = match self.place {
            ZonePlace::At(transform) => ZonePlace::At(transform.moved(by)),
            ZonePlace::Joint(joint) => ZonePlace::Joint(joint),
        };
        Self { place, ..self }
    }

    /// Moves the region along the axes of its place. A joint's z axis runs along its
    /// bone.
    pub fn shifted(self, shift: Vec3) -> Self {
        Self { shift, ..self }
    }

    /// Notices solid bodies as well, such as walls and the ground, where the region cuts
    /// their surface. They are hollow inside.
    pub fn noticing_solids(self) -> Self {
        Self {
            notices_solids: true,
            ..self
        }
    }

    /// A zone where an empty stands in Blender. Its `radius` property makes it a ball,
    /// and otherwise its `size`, three numbers, makes it a box.
    pub fn from_marker(marker: &Marker) -> Result<Self, PropertyError> {
        let properties = &marker.properties;
        let region = if properties.contains("radius") {
            let radius = properties.number("radius")?;
            Region::Ball { radius }
        } else {
            let size = properties.vector("size")?;
            Region::Box { size }
        };
        Ok(Self::at(marker.transform, region))
    }
}

impl Region {
    fn shape(self, scale: f32) -> SharedShape {
        match self {
            Self::Box { size } => {
                let [x, y, z] = (size * scale / 2.0).abs().to_array();
                SharedShape::cuboid(x, y, z)
            }
            Self::Ball { radius } => SharedShape::ball((radius * scale).abs()),
        }
    }
}

/// Every zone and what is in it. Zones ask what overlaps them instead of being bodies,
/// so rays and walking need not know about them, and a body at rest is noticed too.
#[derive(Default)]
pub(super) struct Zones {
    zones: Registry<ZoneId, WatchedZone>,
    crossings: Vec<Crossing>,
}

struct WatchedZone {
    zone: Zone,
    inside: BTreeSet<ObjectId>,
}

impl Zones {
    pub fn add(&mut self, zone: Zone) -> ZoneId {
        let inside = BTreeSet::new();
        self.zones.insert(WatchedZone { zone, inside })
    }

    pub fn remove(&mut self, id: ZoneId) {
        self.zones.remove(id);
    }

    /// Removes the zones on an object's joints.
    pub fn remove_on(&mut self, object: ObjectId) {
        self.zones
            .retain(|_, watched| watched.zone.owner() != Some(object));
    }

    pub fn contains(&self, id: ZoneId) -> bool {
        self.zones.contains_key(id)
    }

    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.zones.len()
    }

    pub fn start_list(&mut self) {
        self.zones.start_list();
    }

    pub fn end_list(&mut self) -> Vec<ZoneId> {
        self.zones.end_list()
    }

    pub fn crossings(&self) -> &[Crossing] {
        &self.crossings
    }

    pub fn objects_in(&self, id: ZoneId) -> impl Iterator<Item = ObjectId> {
        let inside = self.zones.get(id).map(|watched| &watched.inside);
        inside.into_iter().flatten().copied()
    }

    /// Finds out what crossed since the last time.
    pub fn watch(&mut self, rapier: &PhysicsWorld, skeletons: Skeletons) {
        self.crossings.clear();
        for (zone, watched) in self.zones.iter_mut() {
            let now = watched.zone.overlapping(rapier, skeletons);
            let before = std::mem::replace(&mut watched.inside, now);
            let crossed =
                |way| move |&object: &ObjectId| Crossing { zone, object, way };
            let entered = watched.inside.difference(&before).map(crossed(Way::In));
            let left = before.difference(&watched.inside).map(crossed(Way::Out));
            self.crossings.extend(entered.chain(left));
        }
    }
}

impl Zone {
    fn overlapping(
        &self,
        rapier: &PhysicsWorld,
        skeletons: Skeletons,
    ) -> BTreeSet<ObjectId> {
        let Some(transform) = self.transform(skeletons) else {
            return BTreeSet::new();
        };
        let shape = self.region.shape(transform.scale);
        let filter = match self.notices_solids {
            true => QueryFilter::default(),
            false => QueryFilter::exclude_fixed(),
        };
        rapier
            .intersect_shape(to_pose(&transform), &*shape, filter)
            .map(|(_, collider)| object_of(collider))
            .filter(|&object| Some(object) != self.owner())
            .collect()
    }

    /// `None` once the object with the joint is gone.
    fn transform(&self, skeletons: Skeletons) -> Option<Transform> {
        let place = match self.place {
            ZonePlace::At(transform) => transform.matrix(),
            ZonePlace::Joint(joint) => skeletons.matrix(joint, 1.0)?,
        };
        let shifted = place * Affine3A::from_translation(self.shift);
        Some(Transform::from_matrix(shifted.into()))
    }

    fn owner(&self) -> Option<ObjectId> {
        match self.place {
            ZonePlace::At(_) => None,
            ZonePlace::Joint(joint) => Some(joint.object),
        }
    }
}
