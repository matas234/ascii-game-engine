use bevy::ecs::system::SystemParam;
use bevy::gltf::GltfMaterialName;
use bevy::math::Affine3A;
use bevy::prelude::*;
use bevy_rapier3d::prelude::*;
use glyphs::{GlyphMaterial, material_name};

use crate::{Buoyant, PhysicsSystems};

/// Rolling things come to rest in the end.
pub(crate) const SPIN_DAMPING: f32 = 0.4;

/// How a thing takes part in physics. Its shape is made once, when its meshes are
/// loaded, from them and those of its children that have no body of their own.
#[derive(Clone, Component, Debug, PartialEq)]
#[require(Transform, ActiveEvents = ActiveEvents::COLLISION_EVENTS)]
pub enum Body {
    /// Stays where the game puts it and has the exact shape of its meshes, such as
    /// ground and walls. Faces with a `passable` material stop nothing.
    Solid { passable: &'static [&'static str] },
    /// Falls, tumbles and can be pushed.
    Moving { shape: Shape, kilograms: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// The meshes with their hollows filled.
    Hull,
    /// Centred on the thing's origin.
    Ball { radius: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BodyError {
    #[error("the meshes are too flat or too empty to collide with")]
    NoShape,
}

/// Marks a thing whose body could not be made. The log says why.
#[derive(Clone, Component, Copy, Debug)]
pub struct Bodyless;

/// Marks a thing whose body is made.
#[derive(Clone, Component, Copy, Debug)]
struct Made;

type IsWaiting = (Without<Made>, Without<Bodyless>);

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(
        FixedPreUpdate,
        make_bodies
            .in_set(PhysicsSystems::Step)
            .before(PhysicsSet::SyncBackend),
    );
}

fn make_bodies(
    mut commands: Commands,
    waiting: Query<(Entity, &Body), IsWaiting>,
    parts: Parts,
) {
    for (entity, body) in &waiting {
        let Some(meshes) = parts.meshes_of(entity) else {
            continue;
        };
        let mut thing = commands.entity(entity);
        match body.collider(&meshes) {
            Ok(collider) => body.give(&mut thing, collider),
            Err(error) => {
                error!("{entity} has no body: {error}");
                thing.insert(Bodyless);
            }
        }
    }
}

impl Body {
    /// `None` if nothing can ever touch the body.
    fn collider(&self, meshes: &[PlacedMesh]) -> Result<Option<Collider>, BodyError> {
        match *self {
            Self::Solid { passable } => triangles(meshes, passable),
            Self::Moving { shape, .. } => shape.collider(meshes).map(Some),
        }
    }

    fn give(&self, thing: &mut EntityCommands, collider: Option<Collider>) {
        thing.insert(Made);
        if let Some(collider) = collider {
            thing.insert(collider);
        }
        // A solid is a collider alone, since Rapier would write the place of a body
        // back into its `Transform`, rounded.
        if let Self::Moving { kilograms, .. } = *self {
            thing.insert((
                RigidBody::Dynamic,
                Buoyant::default(),
                ColliderMassProperties::Mass(kilograms),
                Friction::coefficient(0.6),
                Damping {
                    linear_damping: 0.0,
                    angular_damping: SPIN_DAMPING,
                },
            ));
        }
    }
}

impl Shape {
    fn collider(self, meshes: &[PlacedMesh]) -> Result<Collider, BodyError> {
        let Self::Ball { radius } = self else {
            let points: Vec<Vec3> =
                meshes.iter().flat_map(PlacedMesh::corners).collect();
            return Collider::convex_hull(&points).ok_or(BodyError::NoShape);
        };
        Ok(Collider::ball(radius))
    }
}

fn triangles(
    meshes: &[PlacedMesh],
    passable: &[&str],
) -> Result<Option<Collider>, BodyError> {
    let corners: Vec<Vec3> = meshes
        .iter()
        .filter(|mesh| !passable.contains(&mesh.material))
        .flat_map(PlacedMesh::corners)
        .collect();
    if corners.is_empty() {
        return Ok(None);
    }
    let triangles = (0..corners.len() as u32 / 3)
        .map(|triangle| [0, 1, 2].map(|corner| triangle * 3 + corner))
        .collect();
    // Without this, things catch on the seams between the triangles of a flat floor.
    let flags = TriMeshFlags::FIX_INTERNAL_EDGES;
    Collider::trimesh_with_flags(corners, triangles, flags)
        .map(Some)
        .map_err(|_| BodyError::NoShape)
}

struct PlacedMesh<'a> {
    mesh: &'a Mesh,
    material: &'a str,
    /// Takes points of the mesh to points of the thing.
    place: Affine3A,
}

impl PlacedMesh<'_> {
    /// Three for each triangle.
    fn corners(&self) -> impl Iterator<Item = Vec3> {
        let triangles = self.mesh.triangles().into_iter().flatten();
        let corners = triangles.flat_map(|triangle| triangle.vertices);
        corners.map(|corner| self.place.transform_point3(corner))
    }
}

type Drawn = (
    &'static Mesh3d,
    Option<&'static GlyphMaterial>,
    Option<&'static GltfMaterialName>,
);

/// What things are made of.
#[derive(SystemParam)]
struct Parts<'w, 's> {
    meshes: Res<'w, Assets<Mesh>>,
    drawn: Query<'w, 's, Drawn>,
    children: Query<'w, 's, &'static Children>,
    /// Parts of the thing above, unlike those with a body of their own.
    places: Query<'w, 's, &'static Transform, Without<Body>>,
}

impl Parts<'_, '_> {
    /// `None` until there are meshes and all of them are loaded.
    fn meshes_of(&self, thing: Entity) -> Option<Vec<PlacedMesh<'_>>> {
        let placed = self.below(thing, Affine3A::IDENTITY);
        let drawn = placed.into_iter().filter_map(|(entity, place)| {
            let (mesh, own, from_file) = self.drawn.get(entity).ok()?;
            Some((mesh, material_name(own, from_file), place))
        });
        let meshes = drawn.map(|(Mesh3d(mesh), material, place)| {
            let mesh = self.meshes.get(mesh)?;
            Some(PlacedMesh {
                mesh,
                material,
                place,
            })
        });
        let meshes: Vec<_> = meshes.collect::<Option<_>>()?;
        (!meshes.is_empty()).then_some(meshes)
    }

    /// An entity and the parts under it, with their places in the thing.
    fn below(&self, entity: Entity, place: Affine3A) -> Vec<(Entity, Affine3A)> {
        let children = self.children.get(entity).into_iter().flatten();
        let parts = children.filter_map(|&child| {
            let own = self.places.get(child).ok()?.compute_affine();
            Some(self.below(child, place * own))
        });
        std::iter::once((entity, place))
            .chain(parts.flatten())
            .collect()
    }
}
