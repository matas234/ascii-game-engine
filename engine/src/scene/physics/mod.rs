//! Bodies that collide, fall and push each other. Rapier does the work, and none of
//! its types leave this module.

mod body;
mod character;
mod convert;
#[cfg(test)]
mod tests;
mod touches;
mod water;
mod zones;

use glam::Vec3;
use rapier3d::prelude::{
    ActiveEvents, ColliderHandle, PhysicsWorld, Ray, RigidBodyBuilder, RigidBodyHandle,
};
use slotmap::{SecondaryMap, SlotMap};

pub(crate) use body::BuiltBody;
pub use body::{Body, BodyError, Capsule, Shape};
pub use character::Footing;
pub use touches::Touch;
pub use water::{Water, WaterId};
pub use zones::{Crossing, Region, Way, Zone, ZoneId};

use self::body::Mover;
use self::character::Character;
use self::convert::{from_pose, from_rapier, to_pose, to_rapier};
use self::touches::{TouchCollector, object_of, tag_of};
use self::water::{Hollow, Waters};
use self::zones::Zones;
use super::{Models, Object, ObjectId, Skeletons, Transform};

const GRAVITY: f32 = 9.81;
/// Rolling things come to rest in the end.
const SPIN_DAMPING: f32 = 0.4;
/// A body that is moved further than this in one update is put there at once, so it
/// does not knock over what is in between.
const FURTHEST_GLIDE: f32 = 1.0;

/// What a ray hit first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    pub object: ObjectId,
    pub position: Vec3,
    /// Points away from the surface.
    pub normal: Vec3,
}

pub(crate) struct Physics {
    rapier: PhysicsWorld,
    bodies: SecondaryMap<ObjectId, Attached>,
    characters: SecondaryMap<ObjectId, Character>,
    /// What moving bodies need to float.
    hollows: SecondaryMap<ObjectId, Hollow>,
    waters: Waters,
    touches: Vec<Touch>,
    zones: Zones,
}

/// An object's body, and where physics last saw the object.
struct Attached {
    handle: RigidBodyHandle,
    seen: Transform,
}

impl Default for Physics {
    fn default() -> Self {
        let rapier = PhysicsWorld {
            gravity: to_rapier(Vec3::NEG_Z * GRAVITY),
            ..PhysicsWorld::default()
        };
        Self {
            rapier,
            bodies: SecondaryMap::new(),
            characters: SecondaryMap::new(),
            hollows: SecondaryMap::new(),
            waters: Waters::default(),
            touches: Vec::new(),
            zones: Zones::default(),
        }
    }
}

impl Physics {
    /// Puts a body in place of any that the object had.
    pub fn add(&mut self, id: ObjectId, transform: &Transform, body: &BuiltBody) {
        self.remove(id);
        let Some(collider) = body.collider.clone() else {
            return;
        };
        let builder = match &body.mover {
            Mover::Nothing => RigidBodyBuilder::fixed(),
            Mover::Forces(hollow) => {
                self.hollows.insert(id, hollow.clone());
                RigidBodyBuilder::dynamic().angular_damping(SPIN_DAMPING)
            }
            Mover::Walking(capsule) => {
                self.characters.insert(id, Character::new(*capsule));
                RigidBodyBuilder::kinematic_position_based()
            }
        };
        let collider = collider
            .user_data(tag_of(id))
            .active_events(ActiveEvents::COLLISION_EVENTS);
        let placed = builder.pose(to_pose(transform));
        let (handle, collider) = self.rapier.insert(placed, collider);
        self.show_to_rays(collider);
        let seen = *transform;
        self.bodies.insert(id, Attached { handle, seen });
    }

    /// Moves a body at once, instead of at the next step.
    pub fn put(&mut self, id: ObjectId, transform: &Transform) {
        let Some(attached) = self.bodies.get_mut(id) else {
            return;
        };
        let rapier = &mut self.rapier;
        let Some(body) = rapier.bodies.get_mut(attached.handle) else {
            return;
        };
        body.set_position(to_pose(transform), true);
        attached.seen = *transform;
        let colliders = body.colliders().to_vec();
        let all = &mut rapier.colliders;
        rapier
            .bodies
            .propagate_modified_body_positions_to_colliders(all);
        colliders
            .into_iter()
            .for_each(|collider| self.show_to_rays(collider));
    }

    /// Rapier lets rays find a collider only after the next step, unless it is told
    /// where the collider is.
    fn show_to_rays(&mut self, handle: ColliderHandle) {
        let rapier = &mut self.rapier;
        if let Some(collider) = rapier.colliders.get(handle) {
            let parameters = &rapier.integration_parameters;
            let bounds = collider.compute_aabb();
            rapier.broad_phase.set_aabb(parameters, handle, bounds);
        }
    }

    pub fn remove(&mut self, id: ObjectId) {
        self.characters.remove(id);
        self.hollows.remove(id);
        if let Some(attached) = self.bodies.remove(id) {
            self.rapier.remove_body(attached.handle);
        }
    }

    /// Removes an object's body and the zones on its joints.
    pub fn forget(&mut self, id: ObjectId) {
        self.remove(id);
        self.zones.remove_on(id);
    }

    /// Moves time on. Bodies follow their objects first, then moving objects follow
    /// their bodies.
    pub fn step(
        &mut self,
        objects: &mut SlotMap<ObjectId, Object>,
        models: &Models,
        seconds: f32,
    ) {
        self.bodies.iter().for_each(|(id, attached)| {
            if let Some(object) = objects.get(id) {
                attached.follow(&object.transform, &mut self.rapier);
            }
        });
        self.float(seconds);
        self.rapier.integration_parameters.dt = seconds;
        let collector = TouchCollector::default();
        self.rapier.step_with_events(&(), &collector);
        self.touches = collector.finish();
        self.bodies.iter_mut().for_each(|(id, attached)| {
            if let Some(object) = objects.get_mut(id) {
                attached.lead(&mut object.transform, &self.rapier);
            }
        });
        self.zones
            .watch(&self.rapier, Skeletons { objects, models });
    }

    fn float(&mut self, seconds: f32) {
        self.waters.advance(seconds);
        for (id, hollow) in &mut self.hollows {
            let handle = self.bodies.get(id).map(|attached| attached.handle);
            let body = handle.and_then(|handle| self.rapier.bodies.get_mut(handle));
            if let Some(body) = body {
                hollow.float(body, &self.waters, seconds);
            }
        }
    }

    pub fn add_water(&mut self, water: Water) -> WaterId {
        // Bodies at rest do not look for water by themselves.
        self.rapier.wake_up_all(true);
        self.waters.add(water)
    }

    pub fn remove_water(&mut self, id: WaterId) {
        self.waters.remove(id);
    }

    pub fn has_water(&self, id: WaterId) -> bool {
        self.waters.contains(id)
    }

    pub fn has_zone(&self, id: ZoneId) -> bool {
        self.zones.contains(id)
    }

    #[cfg(test)]
    pub fn zone_count(&self) -> usize {
        self.zones.count()
    }

    pub fn start_lists(&mut self) {
        self.waters.start_list();
        self.zones.start_list();
    }

    pub fn end_lists(&mut self) -> (Vec<WaterId>, Vec<ZoneId>) {
        (self.waters.end_list(), self.zones.end_list())
    }

    pub fn submerged(&self, id: ObjectId) -> Option<f32> {
        self.hollows.get(id).map(|hollow| hollow.submerged)
    }

    pub fn touches(&self) -> &[Touch] {
        &self.touches
    }

    pub fn add_zone(&mut self, zone: Zone) -> ZoneId {
        self.zones.add(zone)
    }

    pub fn remove_zone(&mut self, id: ZoneId) {
        self.zones.remove(id);
    }

    pub fn crossings(&self) -> &[Crossing] {
        self.zones.crossings()
    }

    pub fn objects_in(&self, id: ZoneId) -> impl Iterator<Item = ObjectId> {
        self.zones.objects_in(id)
    }

    pub fn push(&mut self, id: ObjectId, impulse: Vec3) {
        let handle = self.bodies.get(id).map(|attached| attached.handle);
        let body = handle.and_then(|handle| self.rapier.bodies.get_mut(handle));
        if let Some(body) = body {
            body.apply_impulse(to_rapier(impulse), true);
        }
    }

    pub fn velocity(&self, id: ObjectId) -> Option<Vec3> {
        let handle = self.bodies.get(id)?.handle;
        let body = self.rapier.bodies.get(handle)?;
        Some(from_rapier(body.linvel()))
    }

    pub fn cast_ray(&self, from: Vec3, direction: Vec3, reach: f32) -> Option<RayHit> {
        let direction = direction.try_normalize()?;
        let ray = Ray::new(to_rapier(from), to_rapier(direction));
        let pipeline = self.rapier.query_pipeline();
        let (handle, hit) = pipeline.cast_ray_and_get_normal(&ray, reach, true)?;
        Some(RayHit {
            object: object_of(self.rapier.colliders.get(handle)?),
            position: from + direction * hit.time_of_impact,
            normal: from_rapier(hit.normal),
        })
    }
}

impl Attached {
    /// Takes the body to where the game put the object.
    fn follow(&self, transform: &Transform, rapier: &mut PhysicsWorld) {
        if *transform == self.seen {
            return;
        }
        let Some(body) = rapier.bodies.get_mut(self.handle) else {
            return;
        };
        let distance = transform.position.distance(self.seen.position);
        let pose = to_pose(transform);
        if body.is_kinematic() && distance < FURTHEST_GLIDE {
            body.set_next_kinematic_position(pose);
        } else {
            body.set_position(pose, true);
        }
    }

    /// Takes the object to where physics moved its body.
    fn lead(&mut self, transform: &mut Transform, rapier: &PhysicsWorld) {
        if let Some(body) = rapier.bodies.get(self.handle)
            && body.is_dynamic()
            && !body.is_sleeping()
        {
            *transform = from_pose(body.position(), transform.scale);
        }
        self.seen = *transform;
    }
}
