use std::ops::Range;

use engine::asset::{ClipId, Rig};
use engine::prelude::*;

/// A clip that hits what one joint meets on the way, such as a swing or a bite.
pub struct Strike {
    object: ObjectId,
    clip: ClipId,
    seconds: f32,
    danger: Range<f32>,
    joint: JointId,
    reach: Vec3,
    zone: Zone,
    /// Exists only while it can hit, so nothing is hit that was touched before.
    edge: Option<ZoneId>,
}

/// The part of a body that strikes.
pub struct Edge {
    pub joint: JointId,
    pub region: Region,
    /// The middle of the region along the joint's axes.
    pub reach: Vec3,
}

impl Strike {
    /// `danger` is the share of the clip that can hit, such as 0.3 to 0.6.
    pub fn new(
        object: ObjectId,
        rig: &Rig,
        clip: ClipId,
        danger: Range<f32>,
        edge: Edge,
    ) -> Self {
        let seconds = rig.seconds(clip);
        let zone = Zone::on_joint(edge.joint, edge.region);
        Self {
            object,
            clip,
            seconds,
            danger: danger.start * seconds..danger.end * seconds,
            joint: edge.joint,
            reach: edge.reach,
            zone: zone.shifted(edge.reach).noticing_solids(),
            edge: None,
        }
    }

    pub fn begin(&self, world: &mut World) {
        if let Some(object) = world.object_mut(self.object) {
            object.play_once(self.clip);
            object.set_animation_speed(1.0);
        }
    }

    pub fn seconds(&self) -> f32 {
        self.seconds
    }

    pub fn is_on(&self, world: &World) -> bool {
        self.elapsed(world).is_some_and(|at| at < self.seconds)
    }

    /// The middle of what strikes.
    pub fn place(&self, world: &World) -> Option<Vec3> {
        let joint = world.joint_transform(self.joint)?;
        Some(joint.matrix().transform_point3(self.reach))
    }

    /// What it hit since the last update. Call it in every one.
    pub fn hits(&mut self, world: &mut World) -> Vec<ObjectId> {
        let is_new = |crossing: &&Crossing| {
            Some(crossing.zone) == self.edge && crossing.way == Way::In
        };
        let crossings = world.crossings().iter().filter(is_new);
        let hits = crossings.map(|crossing| crossing.object).collect();
        let elapsed = self.elapsed(world);
        let is_sharp = elapsed.is_some_and(|at| self.danger.contains(&at));
        match self.edge {
            None if is_sharp => self.edge = Some(world.add_zone(self.zone)),
            Some(edge) if !is_sharp => {
                world.remove_zone(edge);
                self.edge = None;
            }
            _ => {}
        }
        hits
    }

    fn elapsed(&self, world: &World) -> Option<f32> {
        world.object(self.object)?.seconds_into(self.clip)
    }
}
