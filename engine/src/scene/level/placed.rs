use std::collections::HashMap;
use std::collections::hash_map::Entry;

use glam::Vec3;
use slotmap::SecondaryMap;

use super::{Contents, Level, PieceId};
use crate::asset::{Marker, ModelKey};
use crate::scene::field::FieldKey;
use crate::scene::{
    BurstId, LightId, ModelId, ObjectId, StoredModel, SwarmId, UnknownMaterial,
    WaterId, World, ZoneId,
};

slotmap::new_key_type! {
    /// Names a level in a world.
    pub struct LevelId;
}

/// A level that was added to a world, and what its parts are called there.
pub(crate) struct PlacedLevel {
    level: Level,
    pub(super) at: Vec3,
    objects: SecondaryMap<PieceId, ObjectId>,
    /// In the level's own order, as are the waters and zones.
    lights: Vec<LightId>,
    waters: Vec<WaterId>,
    zones: Vec<ZoneId>,
    belongings: Vec<Belongings>,
}

/// What goes away with a level.
pub(crate) struct Belongings {
    pub objects: Vec<ObjectId>,
    pub models: Vec<ModelId>,
    pub lights: Vec<LightId>,
    pub waters: Vec<WaterId>,
    pub zones: Vec<ZoneId>,
    pub swarms: Vec<SwarmId>,
    pub bursts: Vec<BurstId>,
    pub fields: Vec<FieldKey>,
    pub levels: Vec<LevelId>,
}

/// Looks things up in a level that is in the world. Skips what was removed since.
#[derive(Clone, Copy)]
pub struct LevelView<'a> {
    pub(super) placed: &'a PlacedLevel,
    pub(super) world: &'a World,
}

impl World {
    /// Adds everything in a level, moved by `at`. The same level can be added many
    /// times.
    pub fn add_level(
        &mut self,
        level: &Level,
        at: Vec3,
    ) -> Result<LevelId, UnknownMaterial> {
        // Finds an unknown material before anything is added.
        let models = self.models_of(level)?;
        self.start_lists();
        let mut placed = self.place_level(level, models, at);
        placed.belongings.push(self.end_lists());
        Ok(self.levels.insert(placed))
    }

    /// Removes everything that came with a level, and frees the models and textures
    /// that nothing else uses.
    pub fn remove_level(&mut self, id: LevelId) {
        let placed = self.levels.remove(id);
        let belongings = placed.into_iter().flat_map(|placed| placed.belongings);
        belongings.for_each(|gone| self.remove_all(gone));
    }

    /// `None` once the level is gone.
    pub fn level(&self, id: LevelId) -> Option<LevelView<'_>> {
        let placed = self.levels.get(id)?;
        let world = self;
        Some(LevelView { placed, world })
    }

    /// Whatever the function adds goes away with the level. Does nothing and gives
    /// `None` once the level is gone.
    pub fn add_to_level<T>(
        &mut self,
        id: LevelId,
        add: impl FnOnce(&mut Self) -> T,
    ) -> Option<T> {
        self.levels.get(id)?;
        self.start_lists();
        let result = add(self);
        let added = self.end_lists();
        match self.levels.get_mut(id) {
            Some(placed) => placed.belongings.push(added),
            // The function removed the level itself.
            None => self.remove_all(added),
        }
        Some(result)
    }

    fn models_of(
        &self,
        level: &Level,
    ) -> Result<HashMap<ModelKey, StoredModel>, UnknownMaterial> {
        let mut models = HashMap::new();
        for model in level.objects().map(|object| &object.model) {
            if let Entry::Vacant(entry) = models.entry(model.key()) {
                entry.insert(StoredModel::new(model, &self.materials)?);
            }
        }
        Ok(models)
    }

    fn place_level(
        &mut self,
        level: &Level,
        models: HashMap<ModelKey, StoredModel>,
        at: Vec3,
    ) -> PlacedLevel {
        let contents = &*level.0;
        for swarm in &contents.swarms {
            self.swarms.add_stored(swarm.clone().moved(at));
        }
        let lights = contents.lights.iter().cloned();
        let waters = contents.waters.iter();
        let zones = contents.zones.iter();
        PlacedLevel {
            level: level.clone(),
            at,
            objects: self.place_objects(contents, models, at),
            lights: lights
                .map(|light| self.add_light(light.moved(at)))
                .collect(),
            waters: waters
                .map(|water| self.add_water(water.moved(at)))
                .collect(),
            zones: zones.map(|zone| self.add_zone(zone.moved(at))).collect(),
            belongings: Vec::new(),
        }
    }

    fn place_objects(
        &mut self,
        contents: &Contents,
        models: HashMap<ModelKey, StoredModel>,
        at: Vec3,
    ) -> SecondaryMap<PieceId, ObjectId> {
        let models: HashMap<ModelKey, ModelId> = models
            .into_iter()
            .map(|(key, stored)| (key, self.models.insert(stored)))
            .collect();
        let mut objects = SecondaryMap::new();
        for (piece_id, piece) in &contents.pieces {
            let Some(&model) = models.get(&piece.object.model.key()) else {
                continue;
            };
            let place = piece.object.transform.moved(at);
            let object = self.spawn(piece.object.with_model(model).placed(place));
            if let Some(body) = &piece.body {
                self.physics.add(object, &place, body);
            }
            objects.insert(piece_id, object);
        }
        objects
    }

    fn remove_all(&mut self, gone: Belongings) {
        gone.levels.iter().for_each(|&id| self.remove_level(id));
        // Zones and lights first, because each object looks for those on its joints.
        gone.zones.iter().for_each(|&id| self.remove_zone(id));
        gone.lights.iter().for_each(|&id| self.remove_light(id));
        gone.objects.iter().for_each(|&id| self.despawn(id));
        gone.waters.iter().for_each(|&id| self.remove_water(id));
        gone.swarms.iter().for_each(|&id| self.swarms.remove(id));
        gone.bursts.iter().for_each(|&id| self.bursts.remove(id));
        let fields = gone.fields.iter();
        fields.for_each(|&key| self.fields.remove_key(key));
        gone.models.iter().for_each(|&id| self.remove_model(id));
    }
}

impl LevelView<'_> {
    /// Finds an object by its name in the level.
    pub fn object(&self, name: &str) -> Option<ObjectId> {
        self.living(self.contents().names.get(name)?)
    }

    /// Every object whose name starts with `prefix`, in the order of their names.
    pub fn objects_named(&self, prefix: &str) -> Vec<ObjectId> {
        let pieces = self.contents().names.starting_with(prefix);
        pieces.filter_map(|piece| self.living(piece)).collect()
    }

    pub fn light(&self, name: &str) -> Option<LightId> {
        let index = self.contents().lights.index_of(name)?;
        let id = self.placed.lights.get(index).copied();
        id.filter(|&id| self.world.lights.contains_key(id))
    }

    pub fn water(&self, name: &str) -> Option<WaterId> {
        let index = self.contents().waters.index_of(name)?;
        let id = self.placed.waters.get(index).copied();
        id.filter(|&id| self.world.physics.has_water(id))
    }

    pub fn zone(&self, name: &str) -> Option<ZoneId> {
        let index = self.contents().zones.index_of(name)?;
        let id = self.placed.zones.get(index).copied();
        id.filter(|&id| self.world.physics.has_zone(id))
    }

    /// A marker, where it ended up in the world.
    pub fn marker(&self, name: &str) -> Option<Marker> {
        let marker = self.contents().markers.get(name)?;
        Some(marker.clone().moved(self.placed.at))
    }

    /// Every marker whose name starts with `prefix`, in the order of their names.
    pub fn markers_named(&self, prefix: &str) -> Vec<Marker> {
        let markers = self.contents().markers.starting_with(prefix).cloned();
        markers.map(|marker| marker.moved(self.placed.at)).collect()
    }

    pub(super) fn contents(&self) -> &Contents {
        &self.placed.level.0
    }

    pub(super) fn living(&self, piece: PieceId) -> Option<ObjectId> {
        let id = self.placed.objects.get(piece).copied();
        id.filter(|&id| self.world.objects.contains_key(id))
    }
}
