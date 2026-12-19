use engine::asset::AssetError;
use engine::prelude::*;
use engine::scene::{LevelView, Sky};

use crate::chapel::Chapel;
use crate::demo::asset;
use crate::dragon::Dragon;
use crate::error::DemoError;
use crate::fox::Fox;
use crate::hero::Hero;

/// Those who live in the moonlit courtyard, and its chapel.
pub struct Courtyard {
    dragon: Dragon,
    fox: Fox,
    chapel: Chapel,
}

/// The models of those who live there.
pub struct Animals {
    dragon: Model,
    fox: Model,
}

impl Animals {
    pub fn load() -> Result<Self, AssetError> {
        Ok(Self {
            dragon: Model::load(asset("models/dragon.blend"))?,
            fox: Model::load(asset("models/fox.glb"))?,
        })
    }
}

impl Courtyard {
    /// Moves everyone into the level, to go away with it.
    pub fn settle(
        world: &mut World,
        level: LevelId,
        animals: &Animals,
    ) -> Result<Self, DemoError> {
        let chapel = chapel_of(world.level(level).ok_or(DemoError::Gone)?)?;
        let spawned = world.add_to_level(level, |world| {
            let dragon = Dragon::spawn(world, &animals.dragon, level)?;
            Ok::<_, DemoError>((dragon, Fox::spawn(world, &animals.fox)?))
        });
        let (dragon, fox) = spawned.ok_or(DemoError::Gone)??;
        Ok(Self {
            dragon,
            fox,
            chapel,
        })
    }

    pub fn update(&mut self, world: &mut World, hero: &mut Hero) {
        if self.dragon.update(world, hero.object()) {
            let from = self.dragon.position(world);
            hero.be_thrown(world, from);
        }
        self.fox.update(world);
        self.chapel.update(world, hero.object());
    }

    pub fn greet(&self, now: f32, ui: &mut Ui) {
        self.chapel.greet(now, ui);
    }

    #[cfg(test)]
    pub fn is_in_the_chapel(&self, world: &World, hero: ObjectId) -> bool {
        let mut inside = world.objects_in(self.chapel.zone());
        inside.any(|object| object == hero)
    }
}

fn chapel_of(level: LevelView) -> Result<Chapel, DemoError> {
    let zone = level.zone("Chapel");
    Ok(Chapel::new(zone.ok_or(DemoError::MissingZone("Chapel"))?))
}

pub fn moonlight() -> Sky {
    Sky {
        sun_direction: vec3(0.35, 0.75, -0.8).normalize(),
        sun_colour: vec3(0.42, 0.55, 0.85),
        ambient: vec3(0.1, 0.13, 0.22),
        ground_ambient: vec3(0.03, 0.03, 0.05),
    }
}
