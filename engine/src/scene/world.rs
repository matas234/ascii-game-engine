use glam::{Vec2, Vec3};
use slotmap::SlotMap;

use super::level::{Belongings, LevelId, PlacedLevel};
use super::registry::Registry;
use super::{
    Body, BodyError, Bursts, Camera, Crossing, Fields, Footing, GustDrift, JointError,
    JointId, Light, LightId, ModelId, Models, Object, ObjectId, Physics, RayHit,
    Skeletons, Sky, StoredModel, Swarms, Touch, Transform, UnknownMaterial, Water,
    WaterId, Wind, Zone, ZoneId,
};
use crate::asset::Model;
use crate::material::Materials;

/// Everything that exists in a game.
#[derive(Default)]
pub struct World {
    pub camera: Camera,
    /// The camera of the last update. `None` if it does not glide from there.
    last_camera: Option<Camera>,
    pub sky: Sky,
    pub materials: Materials,
    pub fields: Fields,
    pub swarms: Swarms,
    pub bursts: Bursts,
    pub wind: Wind,
    gust_drift: GustDrift,
    pub(super) models: Models,
    pub(super) objects: Registry<ObjectId, Object>,
    pub(super) lights: Registry<LightId, Light>,
    pub(super) levels: Registry<LevelId, PlacedLevel>,
    pub(super) physics: Physics,
    seconds: f32,
    tick_seconds: f32,
}

impl World {
    /// Adds a model that objects can then be made from. Every material name it uses
    /// must have been added to `materials`.
    pub fn add_model(&mut self, model: Model) -> Result<ModelId, UnknownMaterial> {
        let stored = StoredModel::new(&model, &self.materials)?;
        Ok(self.models.insert(stored))
    }

    pub fn model(&self, id: ModelId) -> Option<&Model> {
        self.models.get(id).map(|stored| &stored.model)
    }

    /// Frees a model that came from `add_model`. Objects that still have it are no longer
    /// drawn.
    pub fn remove_model(&mut self, id: ModelId) {
        self.models.remove(id);
    }

    pub fn spawn(&mut self, object: Object) -> ObjectId {
        self.objects.insert(object)
    }

    /// Removes an object, its body, and the zones and lights on its joints.
    pub fn despawn(&mut self, id: ObjectId) {
        self.objects.remove(id);
        self.physics.forget(id);
        self.lights.retain(|_, light| !light.is_on(id));
    }

    pub fn object(&self, id: ObjectId) -> Option<&Object> {
        self.objects.get(id)
    }

    pub fn object_mut(&mut self, id: ObjectId) -> Option<&mut Object> {
        self.objects.get_mut(id)
    }

    /// Finds a joint of an animated object by its bone's name in Blender.
    pub fn joint(&self, object: ObjectId, name: &str) -> Result<JointId, JointError> {
        self.skeletons().find(object, name)
    }

    /// Where a joint is now. Its z axis runs along the bone. `None` once the object is
    /// gone.
    pub fn joint_transform(&self, joint: JointId) -> Option<Transform> {
        let matrix = self.skeletons().matrix(joint, 1.0)?;
        Some(Transform::from_matrix(matrix.into()))
    }

    /// Makes an object take part in physics, in place of any body it had. The body
    /// keeps the size the object has now.
    pub fn add_body(&mut self, id: ObjectId, body: &Body) -> Result<(), BodyError> {
        let object = self.objects.get(id).ok_or(BodyError::UnknownObject)?;
        let model = self.models.get(object.model);
        let model = &model.ok_or(BodyError::UnknownObject)?.model;
        let built = body.build(model, object.transform.scale)?;
        self.physics.add(id, &object.transform, &built);
        Ok(())
    }

    /// Walks a character along the ground for one update, in metres a second. Call it
    /// in every update, also to stand still, because it lets the character fall.
    /// `None` if the object has no character body.
    pub fn walk(&mut self, id: ObjectId, velocity: Vec2) -> Option<Footing> {
        let object = self.objects.get_mut(id)?;
        let feet = object.transform.position;
        let walked = self.physics.walk(id, feet, velocity, self.tick_seconds);
        let (moved, footing) = walked?;
        object.transform.position += moved;
        Some(footing)
    }

    /// Makes a character jump so that its feet get `height` metres up. It leaves the
    /// ground in this update's `walk`. Does nothing and gives `false` in the air.
    pub fn jump(&mut self, id: ObjectId, height: f32) -> bool {
        self.physics.jump(id, height)
    }

    /// Knocks a moving body. The impulse is in kilogram metres a second.
    pub fn push(&mut self, id: ObjectId, impulse: Vec3) {
        self.physics.push(id, impulse);
    }

    /// Metres a second. `None` if the object has no body.
    pub fn velocity(&self, id: ObjectId) -> Option<Vec3> {
        self.physics.velocity(id)
    }

    /// Fills a piece of ground with water that moving bodies float in. Draw its surface
    /// with a model of its own.
    pub fn add_water(&mut self, water: Water) -> WaterId {
        self.physics.add_water(water)
    }

    pub fn remove_water(&mut self, id: WaterId) {
        self.physics.remove_water(id);
    }

    /// The share of a moving body that is under water, 0 to 1. `None` if the object has
    /// no such body.
    pub fn submerged(&self, id: ObjectId) -> Option<f32> {
        self.physics.submerged(id)
    }

    /// The first body in the way of a ray. New bodies are found at once, and others where
    /// they were at the start of this update.
    pub fn cast_ray(&self, from: Vec3, direction: Vec3, reach: f32) -> Option<RayHit> {
        self.physics.cast_ray(from, direction, reach)
    }

    /// Objects that began to touch since the last update.
    pub fn touches(&self) -> &[Touch] {
        self.physics.touches()
    }

    /// Starts to watch a region. What is in it already goes in at the next update.
    pub fn add_zone(&mut self, zone: Zone) -> ZoneId {
        self.physics.add_zone(zone)
    }

    /// Stops watching a zone, without reporting that its objects go out.
    pub fn remove_zone(&mut self, id: ZoneId) {
        self.physics.remove_zone(id);
    }

    /// What went into a zone or out of one since the last update.
    pub fn crossings(&self) -> &[Crossing] {
        self.physics.crossings()
    }

    /// What is in a zone, as of the start of this update.
    pub fn objects_in(&self, id: ZoneId) -> impl Iterator<Item = ObjectId> {
        self.physics.objects_in(id)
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

    /// Moves the camera at once instead of gliding there between two updates.
    pub fn teleport_camera(&mut self, camera: Camera) {
        self.camera = camera;
        self.last_camera = None;
    }

    /// The camera `amount` of the way from the last update to this one.
    pub(crate) fn camera_between(&self, amount: f32) -> Camera {
        let last = self.last_camera.unwrap_or(self.camera);
        last.gliding_to(&self.camera, amount)
    }

    /// Notes what is added from now on, for a level to own.
    pub(super) fn start_lists(&mut self) {
        self.objects.start_list();
        self.models.start_list();
        self.lights.start_list();
        self.levels.start_list();
        self.physics.start_lists();
        self.swarms.start_list();
        self.bursts.start_list();
        self.fields.start_list();
    }

    pub(super) fn end_lists(&mut self) -> Belongings {
        let (waters, zones) = self.physics.end_lists();
        Belongings {
            objects: self.objects.end_list(),
            models: self.models.end_list(),
            lights: self.lights.end_list(),
            waters,
            zones,
            swarms: self.swarms.end_list(),
            bursts: self.bursts.end_list(),
            fields: self.fields.end_list(),
            levels: self.levels.end_list(),
        }
    }

    pub(crate) fn begin_tick(&mut self, seconds: f32) {
        self.last_camera = Some(self.camera);
        self.seconds += seconds;
        self.tick_seconds = seconds;
        self.gust_drift = self.gust_drift.after(&self.wind, seconds);
        self.fields.begin_tick();
        self.bursts.begin_tick(self.seconds, seconds);
        self.objects
            .values_mut()
            .for_each(|object| object.begin_tick(seconds));
        self.physics.step(&mut self.objects, &self.models, seconds);
    }

    /// Game time `amount` of the way from the last update to this one.
    pub(crate) fn seconds_between(&self, amount: f32) -> f32 {
        self.seconds + self.tick_seconds * (amount - 1.0)
    }

    /// The gusts `amount` of the way from the last update to this one.
    pub(crate) fn gust_drift_between(&self, amount: f32) -> GustDrift {
        let seconds = self.tick_seconds * (amount - 1.0);
        self.gust_drift.after(&self.wind, seconds)
    }

    pub(crate) fn skeletons(&self) -> Skeletons<'_> {
        Skeletons {
            objects: &self.objects,
            models: &self.models,
        }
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
