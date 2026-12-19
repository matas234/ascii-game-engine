use std::iter::once;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use glam::Affine3A;

use crate::scene::{GridRole, PreviousTransform};

/// Where things and their parts are. Places of parts are added up from their thing and
/// not from the world, because `f32` is too coarse far out.
#[derive(SystemParam)]
pub(crate) struct Places<'w, 's> {
    things:
        Query<'w, 's, (&'static Transform, &'static PreviousTransform), With<GridRole>>,
    transforms: Query<'w, 's, &'static Transform>,
    parents: Query<'w, 's, &'static ChildOf>,
}

impl Places<'_, '_> {
    /// The thing that an entity is or belongs to.
    pub fn thing_of(&self, entity: Entity) -> Option<Entity> {
        self.upwards(entity).find(|&at| self.things.contains(at))
    }

    /// Where a thing is `amount` of the way from the last update to this one.
    pub fn thing_between(&self, thing: Entity, amount: f32) -> Option<Transform> {
        let above = self.parents.iter_ancestors(thing);
        let above = above.filter_map(|at| self.own_between(at, amount));
        let own = self.own_between(thing, amount)?;
        Some(above.fold(own, |below, above| above.mul_transform(below)))
    }

    fn own_between(&self, entity: Entity, amount: f32) -> Option<Transform> {
        let thing = self.things.get(entity).ok();
        let gliding =
            thing.map(|(transform, previous)| previous.gliding_to(transform, amount));
        gliding.or_else(|| self.transforms.get(entity).ok().copied())
    }

    pub fn parent_of(&self, entity: Entity) -> Option<Entity> {
        self.parents.get(entity).ok().map(ChildOf::parent)
    }

    /// Takes points of an entity to points of its parent.
    pub fn own(&self, entity: Entity) -> Affine3A {
        let own = self.transforms.get(entity);
        own.map_or(Affine3A::IDENTITY, Transform::compute_affine)
    }

    /// Takes points of an entity to points of one above it.
    pub fn within(&self, entity: Entity, above: Entity) -> Affine3A {
        self.upwards(entity)
            .take_while(|&at| at != above)
            .fold(Affine3A::IDENTITY, |below, at| self.own(at) * below)
    }

    /// Takes points of an entity to points of the world.
    pub fn in_world(&self, entity: Entity, amount: f32) -> Affine3A {
        self.upwards(entity)
            .filter_map(|at| self.own_between(at, amount))
            .fold(Affine3A::IDENTITY, |below, transform| {
                transform.compute_affine() * below
            })
    }

    fn upwards(&self, entity: Entity) -> impl Iterator<Item = Entity> {
        once(entity).chain(self.parents.iter_ancestors(entity))
    }
}
