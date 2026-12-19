//! The smallest game: a dragon that turns. `cargo run --example hello`

use std::error::Error;

use engine::prelude::*;

#[derive(Settings)]
struct Scales {
    /// Width of a scale in metres.
    size: f32,
    glow: f32,
}

impl Material for Scales {
    const SHADER: Shader = shader!("examples/shaders/scales.wgsl");

    fn look(&self) -> Look {
        Look::new(CellSize::Small).outlined(Outline::Silhouette)
    }
}

struct Hello {
    dragon: ObjectId,
}

impl Game for Hello {
    fn update(&mut self, world: &mut World, _: &Input, tick: &Tick) {
        if let Some(dragon) = world.object_mut(self.dragon) {
            dragon.transform.rotation *= Quat::from_rotation_z(tick.seconds);
        }
    }
}

fn start(world: &mut World) -> Result<Hello, Box<dyn Error + Send + Sync>> {
    // A model names its materials in Blender; the game says what they do.
    for name in ["scales", "belly", "membrane", "horn", "eye"] {
        let (size, glow) = (0.3, 1.5);
        world.materials.add(name, Scales { size, glow });
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/models/dragon.blend");
    let dragon = world.add_model(Model::load(path)?)?;
    let light = Light::at(vec3(5.0, -6.0, 7.0)).reaching(25.0);
    world.add_light(light.with_strength(6.0));
    world.camera.focus = vec3(0.0, 0.0, 2.0);
    Ok(Hello {
        dragon: world.spawn(Object::actor(dragon)),
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    Ok(engine::run(AppSettings::titled("Hello"), start)?)
}
