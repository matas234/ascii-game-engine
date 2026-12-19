use rapier3d::prelude::{ColliderBuilder, SharedShape, TriMeshFlags, Vector};

use super::convert::to_rapier;
use super::water::Hollow;
use crate::asset::Model;

/// How an object takes part in physics.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    /// Stays where the game puts it and has the exact shape of its model, such as
    /// ground and walls. Faces with a `passable` material stop nothing.
    Solid { passable: &'static [&'static str] },
    /// Falls, tumbles and can be pushed.
    Moving { shape: Shape, kilograms: f32 },
    /// Moves only by `World::walk`, stays upright and pushes what is in its way.
    Character(Capsule),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// The model with its hollows filled.
    Hull,
    /// Centred on the object's origin.
    Ball { radius: f32 },
}

/// An upright pill that stands on the object's origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capsule {
    pub radius: f32,
    /// From the feet to the top of the head. At least twice the radius.
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BodyError {
    #[error("the object is not in the world")]
    UnknownObject,
    #[error("the model is too flat or too empty to collide with")]
    NoShape,
}

/// The gap a character keeps to everything, which keeps its movement stable.
pub(super) const CHARACTER_GAP: f32 = 0.02;

/// A body with its shape worked out, which is the slow part. Clones share the shape.
#[derive(Clone)]
pub(crate) struct BuiltBody {
    /// `None` if nothing can ever touch the body.
    pub(super) collider: Option<ColliderBuilder>,
    pub(super) mover: Mover,
}

/// What moves a body.
#[derive(Clone)]
pub(super) enum Mover {
    Nothing,
    Forces(Hollow),
    Walking(Capsule),
}

impl Body {
    pub(crate) fn build(
        &self,
        model: &Model,
        scale: f32,
    ) -> Result<BuiltBody, BodyError> {
        let (collider, mover) = match *self {
            Self::Solid { passable } => {
                (triangles(model, scale, passable)?, Mover::Nothing)
            }
            Self::Moving { shape, kilograms } => {
                let collider = shape.collider(model, scale)?;
                let collider = collider.mass(kilograms).friction(0.6);
                let hollow = Hollow::of(&collider.build());
                (Some(collider), Mover::Forces(hollow))
            }
            Self::Character(capsule) => {
                (Some(capsule.collider()), Mover::Walking(capsule))
            }
        };
        Ok(BuiltBody { collider, mover })
    }
}

impl Shape {
    fn collider(self, model: &Model, scale: f32) -> Result<ColliderBuilder, BodyError> {
        let Self::Ball { radius } = self else {
            let vertices = model.parts().iter().flat_map(|part| &part.vertices);
            let points: Vec<Vector> = vertices
                .map(|vertex| to_rapier(vertex.position * scale))
                .collect();
            return ColliderBuilder::convex_hull(&points).ok_or(BodyError::NoShape);
        };
        Ok(ColliderBuilder::ball(radius * scale))
    }
}

impl Capsule {
    /// The middle of the capsule above the feet, gap included.
    pub(super) fn middle(self) -> f32 {
        self.height / 2.0 + CHARACTER_GAP
    }

    pub(super) fn shape(self) -> SharedShape {
        let half_straight = (self.height / 2.0 - self.radius).max(0.0);
        SharedShape::capsule_z(half_straight, self.radius)
    }

    fn collider(self) -> ColliderBuilder {
        ColliderBuilder::new(self.shape()).translation(Vector::new(
            0.0,
            0.0,
            self.middle(),
        ))
    }
}

fn triangles(
    model: &Model,
    scale: f32,
    passable: &[&str],
) -> Result<Option<ColliderBuilder>, BodyError> {
    let vertices: Vec<Vector> = model
        .parts()
        .iter()
        .filter(|part| !passable.contains(&part.material.as_str()))
        .flat_map(|part| part.triangles().flatten())
        .map(|vertex| to_rapier(vertex.position * scale))
        .collect();
    if vertices.is_empty() {
        return Ok(None);
    }
    let corners = (0..vertices.len() as u32 / 3)
        .map(|triangle| [0, 1, 2].map(|corner| triangle * 3 + corner))
        .collect();
    // Without this, things catch on the seams between the triangles of a flat floor.
    let flags = TriMeshFlags::FIX_INTERNAL_EDGES;
    ColliderBuilder::trimesh_with_flags(vertices, corners, flags)
        .map(Some)
        .map_err(|_| BodyError::NoShape)
}
