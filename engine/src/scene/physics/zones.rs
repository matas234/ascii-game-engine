use std::collections::BTreeSet;

use glam::Vec3;
use rapier3d::prelude::{PhysicsWorld, QueryFilter, SharedShape};
use slotmap::SlotMap;

use super::convert::to_pose;
use super::touches::object_of;
use crate::asset::{Marker, PropertyError};
use crate::scene::{ObjectId, Transform};

slotmap::new_key_type! {
    /// Names a zone in a world.
    pub struct ZoneId;
}

/// A region that stops nothing but notices the characters and moving bodies in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    transform: Transform,
    region: Region,
}

/// The shape of a zone, centred on its place.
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
        Self { transform, region }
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
    zones: SlotMap<ZoneId, WatchedZone>,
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

    pub fn crossings(&self) -> &[Crossing] {
        &self.crossings
    }

    pub fn objects_in(&self, id: ZoneId) -> impl Iterator<Item = ObjectId> {
        let inside = self.zones.get(id).map(|watched| &watched.inside);
        inside.into_iter().flatten().copied()
    }

    /// Finds out what crossed since the last time.
    pub fn watch(&mut self, rapier: &PhysicsWorld) {
        self.crossings.clear();
        for (zone, watched) in &mut self.zones {
            let now = watched.zone.overlapping(rapier);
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
    fn overlapping(&self, rapier: &PhysicsWorld) -> BTreeSet<ObjectId> {
        let shape = self.region.shape(self.transform.scale);
        let pose = to_pose(&self.transform);
        let filter = QueryFilter::exclude_fixed();
        let found = rapier.intersect_shape(pose, &*shape, filter);
        found.map(|(_, collider)| object_of(collider)).collect()
    }
}
