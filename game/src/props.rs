use engine::prelude::*;
use engine::scene::{BodyError, LevelView};

use crate::courtyard::{CourtyardError, asset};
use crate::pond::{Pond, Wake};

/// The chapel's floor, where things can be stacked at once.
const FLOOR: f32 = 0.3;
const CRATE: &str = "crate";
const BARREL: &str = "barrel";
const CRATE_SIDE: f32 = 0.8;
const BARREL_HEIGHT: f32 = 0.96;
const CRATE_KILOGRAMS: f32 = 60.0;
const BARREL_KILOGRAMS: f32 = 50.0;
/// Below everything. What gets here has fallen off the edge of the world.
pub const ABYSS: f32 = -10.0;

/// Crates and barrels to push around.
pub struct Props {
    props: Vec<Prop>,
}

struct Prop {
    object: ObjectId,
    wake: Wake,
    is_wet: bool,
}

impl Props {
    /// Puts them into the level.
    pub fn fill(level: &mut Level) -> Result<(), CourtyardError> {
        let crates = Model::load(asset("models/crate.blend"))?;
        let barrels = Model::load(asset("models/barrel.blend"))?;
        for spot in crate_spots() {
            spawn(level, CRATE, &crates, spot, CRATE_KILOGRAMS)?;
        }
        for spot in barrel_spots() {
            spawn(level, BARREL, &barrels, spot, BARREL_KILOGRAMS)?;
        }
        Ok(())
    }

    /// Those of a level that is in the world.
    pub fn of(level: LevelView) -> Self {
        let objects = [CRATE, BARREL].map(|name| level.objects_named(name));
        let props = objects.into_iter().flatten().map(Prop::new);
        Self {
            props: props.collect(),
        }
    }

    /// Forgets what has fallen off the edge of the world and ripples the pond around
    /// what floats.
    pub fn update(&mut self, world: &mut World, pond: &Pond, tick: &Tick) {
        self.props.retain(|prop| {
            let is_here = prop.position(world).is_some_and(|at| at.z > ABYSS);
            if !is_here {
                world.despawn(prop.object);
            }
            is_here
        });
        let props = self.props.iter_mut();
        props.for_each(|prop| prop.ripple(world, pond, tick));
    }

    #[cfg(test)]
    pub fn positions(&self, world: &World) -> Vec<Vec3> {
        let props = self.props.iter();
        props.filter_map(|prop| prop.position(world)).collect()
    }

    #[cfg(test)]
    pub fn floating(&self, world: &World) -> usize {
        let props = self.props.iter();
        props.filter(|prop| prop.is_afloat(world)).count()
    }
}

impl Prop {
    fn new(object: ObjectId) -> Self {
        Self {
            object,
            wake: Wake::every(0.1),
            is_wet: false,
        }
    }

    fn position(&self, world: &World) -> Option<Vec3> {
        let object = world.object(self.object)?;
        Some(object.transform.position)
    }

    fn is_afloat(&self, world: &World) -> bool {
        let submerged = world.submerged(self.object);
        submerged.is_some_and(|share| share > 0.0 && share < 1.0)
    }

    /// Splashes when it falls in. Faster things press the water deeper.
    fn ripple(&mut self, world: &mut World, pond: &Pond, tick: &Tick) {
        let (Some(position), Some(velocity)) =
            (self.position(world), world.velocity(self.object))
        else {
            return;
        };
        let speed = velocity.length();
        let is_afloat = self.is_afloat(world);
        let was_wet = std::mem::replace(&mut self.is_wet, is_afloat);
        if is_afloat && !was_wet {
            pond.splash(world, position, speed);
        }
        if is_afloat && self.wake.moves(speed * tick.seconds) {
            let depth = (0.06 + 0.12 * speed).min(0.5);
            pond.press(world, position, 0.6, depth);
        }
    }
}

/// A small pyramid in the chapel, and crates dropped on the grass and into the pond.
fn crate_spots() -> impl Iterator<Item = Vec3> {
    let pyramid = [(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)];
    let stacked = pyramid.map(|(along, level)| {
        let x = 15.5 + along * (CRATE_SIDE + 0.06);
        vec3(x, 7.0, FLOOR + CRATE_SIDE * (level + 0.5))
    });
    let dropped = [vec3(-10.6, -12.4, 1.6), vec3(-9.4, -13.4, 1.6)];
    let adrift = [vec3(-5.2, 2.6, 0.8), vec3(-2.4, -0.6, 1.1)];
    stacked.into_iter().chain(dropped).chain(adrift)
}

fn barrel_spots() -> impl Iterator<Item = Vec3> {
    let chapel = FLOOR + BARREL_HEIGHT / 2.0;
    [
        vec3(17.6, 7.2, chapel),
        vec3(18.3, 7.6, chapel),
        vec3(-10.2, -10.9, 1.6),
        vec3(-4.0, 3.4, 1.4),
    ]
    .into_iter()
}

fn spawn(
    level: &mut Level,
    name: &str,
    model: &Model,
    position: Vec3,
    kilograms: f32,
) -> Result<(), BodyError> {
    let piece = level.spawn(name, Object::actor(model.clone()).at(position));
    let shape = Shape::Hull;
    level.add_body(piece, &Body::Moving { shape, kilograms })
}
