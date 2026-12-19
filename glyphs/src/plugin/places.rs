use std::iter::once;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use glam::Affine3A;

use crate::scene::{GridRole, PreviousTransform};

/// Where things and their parts are. Places of parts are added up from their thing and
/// not from the world, because `f32` is too coarse far out.
#[derive(SystemParam)]
pub(super) struct Places<'w, 's> {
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

    /// Takes points of a part to points of its thing.
    pub fn within(&self, part: Entity, thing: Entity) -> Affine3A {
        let below = self.upwards(part).take_while(|&at| at != thing);
        self.combined(below)
    }

    pub fn in_world(&self, entity: Entity, amount: f32) -> Affine3A {
        let thing = self.thing_of(entity);
        let placed = thing.and_then(|thing| {
            let place = self.thing_between(thing, amount)?;
            Some(place.compute_affine() * self.within(entity, thing))
        });
        placed.unwrap_or_else(|| self.combined(self.upwards(entity)))
    }

    fn upwards(&self, entity: Entity) -> impl Iterator<Item = Entity> {
        once(entity).chain(self.parents.iter_ancestors(entity))
    }

    fn combined(&self, upwards: impl Iterator<Item = Entity>) -> Affine3A {
        upwards
            .filter_map(|at| self.transforms.get(at).ok())
            .fold(Affine3A::IDENTITY, |below, transform| {
                transform.compute_affine() * below
            })
    }
}
