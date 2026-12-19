use engine::prelude::*;
use engine::scene::{BodyError, ModelId};

use crate::courtyard::{CourtyardError, asset};

/// The chapel's floor, where things can be stacked at once.
const FLOOR: f32 = 0.3;
const CRATE_SIDE: f32 = 0.8;
const BARREL_HEIGHT: f32 = 0.96;
/// Below everything. What gets here has fallen off the edge of the world.
pub const ABYSS: f32 = -10.0;

/// Crates and barrels to push around.
pub struct Props {
    objects: Vec<ObjectId>,
}

impl Props {
    pub fn place(world: &mut World) -> Result<Self, CourtyardError> {
        let crates = world.add_model(Model::load(asset("models/crate.blend"))?)?;
        let barrels = world.add_model(Model::load(asset("models/barrel.blend"))?)?;
        let crates = crate_spots().map(|spot| (crates, spot, 18.0));
        let barrels = barrel_spots().map(|spot| (barrels, spot, 25.0));
        let objects = crates
            .chain(barrels)
            .map(|(model, spot, kilograms)| spawn(world, model, spot, kilograms))
            .collect::<Result<_, _>>()?;
        Ok(Self { objects })
    }

    /// Forgets what has fallen off the edge of the world.
    pub fn update(&mut self, world: &mut World) {
        let is_lost = |world: &World, id| {
            let object = world.object(id);
            object.is_none_or(|object| object.transform.position.z < ABYSS)
        };
        self.objects.retain(|&id| {
            let lost = is_lost(world, id);
            if lost {
                world.despawn(id);
            }
            !lost
        });
    }
}

/// A small pyramid in the chapel and two crates dropped on the grass.
fn crate_spots() -> impl Iterator<Item = Vec3> {
    let pyramid = [(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)];
    let stacked = pyramid.map(|(along, level)| {
        let x = 15.5 + along * (CRATE_SIDE + 0.06);
        vec3(x, 7.0, FLOOR + CRATE_SIDE * (level + 0.5))
    });
    let dropped = [vec3(-10.6, -12.4, 1.6), vec3(-9.4, -13.4, 1.6)];
    stacked.into_iter().chain(dropped)
}

fn barrel_spots() -> impl Iterator<Item = Vec3> {
    let chapel = FLOOR + BARREL_HEIGHT / 2.0;
    [
        vec3(17.6, 7.2, chapel),
        vec3(18.3, 7.6, chapel),
        vec3(-10.2, -10.9, 1.6),
    ]
    .into_iter()
}

fn spawn(
    world: &mut World,
    model: ModelId,
    position: Vec3,
    kilograms: f32,
) -> Result<ObjectId, BodyError> {
    let object = world.spawn(Object::actor(model).at(position));
    let shape = Shape::Hull;
    world.add_body(object, &Body::Moving { shape, kilograms })?;
    Ok(object)
}
