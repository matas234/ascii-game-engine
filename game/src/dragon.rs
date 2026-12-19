use engine::asset::ClipId;
use engine::prelude::*;

use crate::courtyard::CourtyardError;
use crate::strike::{Edge, Strike};

/// How long it roars before it bites again.
const REST_SECONDS: f32 = 1.6;
/// Where it bites, from its feet. It faces -y.
const REACH: Vec3 = vec3(0.0, -2.9, 1.0);
const REACH_RADIUS: f32 = 0.7;

/// Roars at who comes into its lair and bites who comes too close.
pub struct Dragon {
    object: ObjectId,
    lair: ZoneId,
    reach: ZoneId,
    idle: ClipId,
    roar: ClipId,
    bite: Strike,
    rested_at: f32,
}

impl Dragon {
    /// Puts it where the level has a marker for it.
    pub fn spawn(
        world: &mut World,
        dragon: &Model,
        level: LevelId,
    ) -> Result<Self, CourtyardError> {
        let here = world.level(level).ok_or(CourtyardError::Gone)?;
        let place = here.marker("Dragon");
        let place = place.ok_or(CourtyardError::MissingMarker("Dragon"))?;
        let lair = here.zone("Dragon's lair");
        let lair = lair.ok_or(CourtyardError::MissingZone("Dragon's lair"))?;
        let place = place.transform;
        let rig = dragon
            .rig()
            .ok_or(CourtyardError::DragonClip("Idle"))?
            .clone();
        let clip = |name| rig.clip(name).ok_or(CourtyardError::DragonClip(name));
        let (idle, roar) = (clip("Idle")?, clip("Roar")?);
        let model = world.add_model(dragon.clone())?;
        let object = Object::actor(model).placed(place).playing(idle);
        let object = world.spawn(object);
        world.add_body(object, &Body::Solid { passable: &[] })?;
        let teeth = Edge {
            joint: world.joint(object, "jaw")?,
            region: Region::Ball { radius: 0.45 },
            reach: Vec3::Z * 0.6,
        };
        let radius = REACH_RADIUS;
        let reach = Zone::at(place, Region::Ball { radius }).shifted(REACH);
        Ok(Self {
            object,
            lair,
            reach: world.add_zone(reach),
            idle,
            roar,
            bite: Strike::new(object, &rig, clip("Bite")?, 0.3..0.56, teeth),
            rested_at: 0.0,
        })
    }

    /// Whether it bit the hero just now.
    pub fn update(&mut self, world: &mut World, hero: ObjectId) -> bool {
        let has_bitten = self.bite.hits(world).contains(&hero);
        if !self.bite.is_on(world) {
            self.choose(world, hero);
        }
        has_bitten
    }

    pub fn position(&self, world: &World) -> Vec3 {
        let object = world.object(self.object);
        object.map_or(Vec3::ZERO, |object| object.transform.position)
    }

    fn choose(&mut self, world: &mut World, hero: ObjectId) {
        let is_in = |zone| world.objects_in(zone).any(|object| object == hero);
        let (is_near, is_in_reach) = (is_in(self.lair), is_in(self.reach));
        let now = world.seconds();
        if is_in_reach && now > self.rested_at {
            self.bite.begin(world);
            self.rested_at = now + REST_SECONDS + self.bite.seconds();
        } else if let Some(object) = world.object_mut(self.object) {
            object.play(if is_near { self.roar } else { self.idle });
        }
    }
}
