use engine::prelude::*;

use crate::courtyard::{CourtyardError, asset};
use crate::materials;

const PLACE: Vec3 = vec3(-13.4, -10.0, 1.5);
/// The file is in centimetres.
const SCALE: f32 = 0.011;

/// Stands near the start and looks around. Its colours come from a texture.
pub struct Fox {
    object: ObjectId,
}

impl Fox {
    pub fn spawn(world: &mut World) -> Result<Self, CourtyardError> {
        materials::add_fox_materials(world);
        let fox = Model::load(asset("models/fox.glb"))?;
        let survey = fox.rig().and_then(|rig| rig.clip("Survey"));
        let survey = survey.ok_or(CourtyardError::FoxClip("Survey"))?;
        let model = world.add_model(fox)?;
        let transform = Transform {
            position: PLACE,
            rotation: Quat::from_rotation_z(1.0),
            scale: SCALE,
        };
        let object =
            world.spawn(Object::actor(model).placed(transform).playing(survey));
        let size = Capsule {
            radius: 0.25,
            height: 0.8,
        };
        world.add_body(object, &Body::Character(size))?;
        Ok(Self { object })
    }

    pub fn update(&self, world: &mut World) {
        world.walk(self.object, Vec2::ZERO);
    }
}
