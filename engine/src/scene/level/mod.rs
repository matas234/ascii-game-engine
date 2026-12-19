//! Levels: filled like a world, on any thread, then added to one and removed whole.

mod ground;
mod memory;
mod names;
mod placed;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use glam::{Vec2, Vec3};
use slotmap::SlotMap;

use self::ground::Grounds;
use self::names::{Named, Names};
use super::physics::BuiltBody;
use super::swarm::{Random, scattered};
use super::{
    Body, BodyError, Light, Object, Root, StoredSwarm, SwarmRule, Water, Zone,
};
use crate::asset::{AssetError, LevelFile, Marker, Model, ModelKey};

pub use memory::LevelMemory;
pub(crate) use placed::{Belongings, PlacedLevel};
pub use placed::{LevelId, LevelView};

slotmap::new_key_type! {
    /// Names an object of a level that is still being filled.
    pub struct PieceId;
}

/// A part of a world that comes and goes as a whole. Places in it count from its own
/// centre. Clones share models, shapes and swarms, so they cost little.
///
/// A name that is taken gets a number, as in Blender: `barrel`, `barrel.001`. Objects,
/// lights, water, zones and markers each have names of their own.
#[derive(Clone, Default)]
pub struct Level(Arc<Contents>);

#[derive(Clone, Default)]
struct Contents {
    pieces: SlotMap<PieceId, Piece>,
    names: Names<PieceId>,
    lights: Named<Light>,
    waters: Named<Water>,
    zones: Named<Zone>,
    markers: Named<Marker>,
    swarms: Vec<StoredSwarm>,
    grounds: Grounds,
}

#[derive(Clone)]
struct Piece {
    name: String,
    object: Object<Model>,
    body: Option<BuiltBody>,
}

impl Level {
    /// An empty level, to fill in code.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads a `.blend`, `.glb` or `.gltf`. Its meshes become scenery, and its empties
    /// become markers.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, AssetError> {
        let file = LevelFile::load(path.as_ref())?;
        let mut level = Self::new();
        for object in file.objects {
            let scenery = Object::scenery(object.model).placed(object.transform);
            level.spawn(object.name, scenery);
        }
        let markers = file.markers.into_iter();
        markers.for_each(|marker| level.add_marker(marker));
        Ok(level)
    }

    pub fn spawn(&mut self, name: impl Into<String>, object: Object<Model>) -> PieceId {
        let contents = self.contents();
        contents.grounds.forget(object.model.material_names());
        let names = &mut contents.names;
        contents.pieces.insert_with_key(|piece| Piece {
            name: names.add(name.into(), piece),
            object,
            body: None,
        })
    }

    /// Finds an object by its name, such as one from Blender.
    pub fn piece(&self, name: &str) -> Option<PieceId> {
        self.0.names.get(name)
    }

    pub fn despawn(&mut self, piece: PieceId) {
        let contents = self.contents();
        if let Some(piece) = contents.pieces.remove(piece) {
            contents.names.remove(&piece.name);
            let materials = piece.object.model.material_names();
            contents.grounds.forget(materials);
        }
    }

    /// Makes an object take part in physics, in place of any body it had. Scenery that
    /// can move from now on becomes an actor.
    pub fn add_body(&mut self, piece: PieceId, body: &Body) -> Result<(), BodyError> {
        let piece = self.contents().pieces.get_mut(piece);
        let piece = piece.ok_or(BodyError::UnknownObject)?;
        let object = &mut piece.object;
        piece.body = Some(body.build(&object.model, object.transform.scale)?);
        match body {
            Body::Solid { .. } => {}
            Body::Moving { .. } | Body::Character(_) => object.become_actor(),
        }
        Ok(())
    }

    /// Gives a `Body::Solid` to every object that has no body. Faces with a `passable`
    /// material stop nothing.
    pub fn make_solid_except(
        &mut self,
        passable: &'static [&'static str],
    ) -> Result<(), BodyError> {
        let solid = Body::Solid { passable };
        // Objects with the same model share their shape.
        let mut built: HashMap<(ModelKey, u32), BuiltBody> = HashMap::new();
        let pieces = self.contents().pieces.values_mut();
        for piece in pieces.filter(|piece| piece.body.is_none()) {
            let model = &piece.object.model;
            let scale = piece.object.transform.scale;
            let key = (model.key(), scale.to_bits());
            let body = match built.get(&key) {
                Some(body) => body.clone(),
                None => solid.build(model, scale)?,
            };
            built.insert(key, body.clone());
            piece.body = Some(body);
        }
        Ok(())
    }

    pub fn add_light(&mut self, name: impl Into<String>, light: Light) {
        self.contents().lights.add(name.into(), light);
    }

    pub fn add_water(&mut self, name: impl Into<String>, water: Water) {
        self.contents().waters.add(name.into(), water);
    }

    pub fn add_zone(&mut self, name: impl Into<String>, zone: Zone) {
        self.contents().zones.add(name.into(), zone);
    }

    /// Marks a place, as an empty does in Blender.
    pub fn add_marker(&mut self, marker: Marker) {
        self.contents().markers.add(marker.name.clone(), marker);
    }

    pub fn marker(&self, name: &str) -> Option<&Marker> {
        self.0.markers.get(name)
    }

    /// Every marker whose name starts with `prefix`, in the order of their names.
    pub fn markers_named(&self, prefix: &str) -> Vec<Marker> {
        self.0.markers.starting_with(prefix).cloned().collect()
    }

    pub fn add_swarm<R: SwarmRule>(&mut self, roots: Vec<Root>, rule: R) {
        self.contents().swarms.push(StoredSwarm::new(&roots, &rule));
    }

    /// Roots spread over every face that uses `material`.
    pub fn roots_on(
        &self,
        material: &str,
        per_square_metre: f32,
        seed: u64,
    ) -> Vec<Root> {
        let mut random = Random(seed);
        let roots = self.objects().flat_map(|object| {
            let (model, place) = (&object.model, &object.transform);
            scattered(model, material, place, per_square_metre, &mut random)
        });
        roots.collect()
    }

    /// The highest point at a spot on the faces that use `material`. `None` if there
    /// are none.
    pub fn ground_at(&self, material: &str, at: Vec2) -> Option<Vec3> {
        let triangles = || {
            self.objects()
                .flat_map(|object| triangles_of(object, material))
                .collect()
        };
        let height = self.0.grounds.height(material, at, triangles)?;
        Some(at.extend(height))
    }

    fn objects(&self) -> impl Iterator<Item = &Object<Model>> {
        self.0.pieces.values().map(|piece| &piece.object)
    }

    fn contents(&mut self) -> &mut Contents {
        Arc::make_mut(&mut self.0)
    }
}

/// Where the faces with a material are in the level.
fn triangles_of(
    object: &Object<Model>,
    material: &str,
) -> impl Iterator<Item = [Vec3; 3]> {
    let matrix = object.transform.matrix();
    let parts = object.model.parts().iter();
    parts
        .filter(move |part| part.material == material)
        .flat_map(|part| part.triangles())
        .map(move |corners| corners.map(|at| matrix.transform_point3(at.position)))
}

impl std::fmt::Debug for Level {
    fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        let names = self.0.pieces.values().map(|piece| &piece.name);
        out.debug_set().entries(names).finish()
    }
}
