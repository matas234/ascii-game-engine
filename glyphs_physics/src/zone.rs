use std::collections::BTreeSet;

use bevy::gltf::GltfExtras;
use bevy::prelude::*;
use bevy::transform::helper::TransformHelper;
use bevy_rapier3d::prelude::*;
use serde::Deserialize;

use crate::PhysicsSystems;

/// A region around its entity that stops nothing but notices the characters and moving
/// bodies in it: a room, a pressure plate, or the blade of a sword. As a child of a
/// joint it moves with the joint. It never notices what it is a child of.
#[derive(Clone, Component, Copy, Debug, PartialEq)]
#[require(Transform, Inside)]
pub struct Zone {
    pub region: Region,
    /// Notices solid bodies as well, such as walls and the ground, where the region
    /// cuts their surface. They are hollow inside.
    pub notices_solids: bool,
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

/// What is in a zone, as of the last step.
#[derive(Clone, Component, Debug, Default, PartialEq, Eq)]
pub struct Inside(BTreeSet<Entity>);

/// A thing went into a zone or out of it. One that is despawned goes out too.
#[derive(Clone, Copy, Debug, Message, PartialEq, Eq)]
pub struct Crossing {
    pub zone: Entity,
    pub thing: Entity,
    pub way: Way,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    In,
    Out,
}

#[derive(Debug, thiserror::Error)]
pub enum ZoneError {
    #[error("the zone's properties cannot be read: {0}")]
    Unreadable(#[from] serde_json::Error),
    #[error("a zone needs a `size` of three numbers or a `radius`")]
    NoRegion,
}

pub(crate) fn plugin(app: &mut App) {
    app.add_message::<Crossing>().add_systems(
        FixedPreUpdate,
        watch
            .in_set(PhysicsSystems::Step)
            .after(PhysicsSet::Writeback),
    );
}

#[derive(Deserialize)]
struct Extras {
    radius: Option<f32>,
    size: Option<[f32; 3]>,
}

impl Zone {
    pub fn new(region: Region) -> Self {
        Self {
            region,
            notices_solids: false,
        }
    }

    pub fn noticing_solids(self) -> Self {
        Self {
            notices_solids: true,
            ..self
        }
    }

    /// A zone for an empty from Blender. Its `radius` property makes it a ball, and
    /// otherwise its `size`, three numbers, makes it a box.
    pub fn from_extras(extras: &GltfExtras) -> Result<Self, ZoneError> {
        let Extras { radius, size } = serde_json::from_str(&extras.value)?;
        let ball = radius.map(|radius| Region::Ball { radius });
        let region = ball.or(size.map(|size| Region::Box { size: size.into() }));
        region.map(Self::new).ok_or(ZoneError::NoRegion)
    }
}

impl Region {
    fn collider(self, scale: Vec3) -> Collider {
        match self {
            Self::Box { size } => {
                let half = (size * scale / 2.0).abs();
                Collider::cuboid(half.x, half.y, half.z)
            }
            Self::Ball { radius } => {
                Collider::ball(radius.abs() * scale.abs().max_element())
            }
        }
    }
}

impl Inside {
    pub fn contains(&self, thing: Entity) -> bool {
        self.0.contains(&thing)
    }

    pub fn iter(&self) -> impl Iterator<Item = Entity> {
        self.0.iter().copied()
    }
}

/// Finds out what crossed since the last step. Zones ask what overlaps them instead of
/// being sensors, so rays and walking need not know about them, and a body at rest is
/// noticed too.
fn watch(
    mut zones: Query<(Entity, &Zone, &mut Inside)>,
    places: TransformHelper,
    parents: Query<&ChildOf>,
    rapier: ReadRapierContext,
    mut crossings: MessageWriter<Crossing>,
) -> Result {
    let rapier = rapier.single()?;
    for (entity, zone, mut inside) in &mut zones {
        // Bevy's `GlobalTransform` is from before the step.
        let place = places.compute_global_transform(entity)?.compute_transform();
        let carriers: Vec<Entity> = parents.iter_ancestors(entity).collect();
        let now = zone.overlapping(&rapier, &place, &carriers);
        if inside.0 == now {
            continue;
        }
        let before = std::mem::replace(&mut inside.0, now);
        let crossed = |way| {
            move |&thing: &Entity| Crossing {
                zone: entity,
                thing,
                way,
            }
        };
        let entered = inside.0.difference(&before).map(crossed(Way::In));
        let left = before.difference(&inside.0).map(crossed(Way::Out));
        crossings.write_batch(entered.chain(left));
    }
    Ok(())
}

impl Zone {
    fn overlapping(
        &self,
        rapier: &RapierContext,
        place: &Transform,
        carriers: &[Entity],
    ) -> BTreeSet<Entity> {
        let region = self.region.collider(place.scale);
        let filter = match self.notices_solids {
            true => QueryFilter::default(),
            false => QueryFilter::exclude_fixed(),
        };
        // A body can have its colliders on its children.
        let thing_of = |collider| {
            let bodies = rapier.rigidbody_set;
            let body = rapier.colliders.collider_parent(bodies, collider);
            body.unwrap_or(collider)
        };
        rapier.with_query_pipeline(filter, |pipeline| {
            pipeline
                .intersect_shape(place.translation, place.rotation, &region)
                .map(|(collider, _)| thing_of(collider))
                .filter(|thing| !carriers.contains(thing))
                .collect()
        })
    }
}
