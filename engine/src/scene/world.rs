use std::collections::HashMap;
use std::sync::Arc;

use glam::Vec2;
use slotmap::SlotMap;

use super::{
    Camera, Fields, Light, LightId, ModelId, Models, Object, ObjectId, Sky,
    StoredModel, Swarms, UnknownMaterial,
};
use crate::asset::{Level, Model};
use crate::material::Materials;

/// Everything that exists in a game.
#[derive(Default)]
pub struct World {
    pub camera: Camera,
    pub sky: Sky,
    pub materials: Materials,
    pub fields: Fields,
    pub swarms: Swarms,
    /// Which way the wind blows along the ground and how fast, in metres a second.
    /// Shaders feel it through `wind_at`.
    pub wind: Vec2,
    models: Models,
    objects: SlotMap<ObjectId, Object>,
    lights: SlotMap<LightId, Light>,
    seconds: f32,
    tick_seconds: f32,
}

impl World {
    /// Adds a model that objects can then be made from. Every material name it uses
    /// must have been added to `materials`.
    pub fn add_model(&mut self, model: Model) -> Result<ModelId, UnknownMaterial> {
        let stored = StoredModel::new(model, &self.materials)?;
        Ok(self.models.insert(stored))
    }

    pub fn model(&self, id: ModelId) -> Option<&Arc<Model>> {
        self.models.get(id).map(|stored| &stored.model)
    }

    /// Adds a level's models and places its objects as scenery. The result finds an
    /// object by its name in Blender.
    pub fn add_level(
        &mut self,
        level: &Level,
    ) -> Result<HashMap<String, ObjectId>, UnknownMaterial> {
        let models = level
            .models
            .iter()
            .map(|model| self.add_model(model.clone()))
            .collect::<Result<Vec<_>, _>>()?;
        let place = |object: &crate::asset::LevelObject| {
            let model = models.get(object.model)?;
            let scenery = Object::scenery(*model).placed(object.transform);
            Some((object.name.clone(), self.spawn(scenery)))
        };
        Ok(level.objects.iter().filter_map(place).collect())
    }

    pub fn spawn(&mut self, object: Object) -> ObjectId {
        self.objects.insert(object)
    }

    pub fn despawn(&mut self, id: ObjectId) {
        self.objects.remove(id);
    }

    pub fn object(&self, id: ObjectId) -> Option<&Object> {
        self.objects.get(id)
    }

    pub fn object_mut(&mut self, id: ObjectId) -> Option<&mut Object> {
        self.objects.get_mut(id)
    }

    pub fn add_light(&mut self, light: Light) -> LightId {
        self.lights.insert(light)
    }

    pub fn remove_light(&mut self, id: LightId) {
        self.lights.remove(id);
    }

    pub fn light_mut(&mut self, id: LightId) -> Option<&mut Light> {
        self.lights.get_mut(id)
    }

    /// Seconds of game time up to the latest update.
    pub fn seconds(&self) -> f32 {
        self.seconds
    }

    pub(crate) fn begin_tick(&mut self, seconds: f32) {
        self.seconds += seconds;
        self.tick_seconds = seconds;
        self.fields.begin_tick();
        self.objects
            .values_mut()
            .for_each(|object| object.begin_tick(seconds));
    }

    /// Game time `amount` of the way from the last update to this one.
    pub(crate) fn seconds_between(&self, amount: f32) -> f32 {
        self.seconds + self.tick_seconds * (amount - 1.0)
    }

    pub(crate) fn models(&self) -> &Models {
        &self.models
    }

    pub(crate) fn objects(&self) -> &SlotMap<ObjectId, Object> {
        &self.objects
    }

    pub(crate) fn lights(&self) -> impl Iterator<Item = &Light> {
        self.lights.values()
    }
}
