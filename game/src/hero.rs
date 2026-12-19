use engine::asset::{ClipId, Model, Rig};
use engine::prelude::*;
use engine::scene::{BodyError, JointError, LightId, ModelId};

use crate::strike::{Edge, Strike};

const WALK_SPEED: f32 = 1.9;
const RUN_SPEED: f32 = 4.2;
// How fast the feet move in the clips as made in Blender, in metres a second.
const WALK_CLIP_SPEED: f32 = 0.94;
const RUN_CLIP_SPEED: f32 = 2.84;
const JUMP_HEIGHT: f32 = 1.0;
/// How much of its speed the hero keeps during a swing.
const SWING_SPEED: f32 = 0.2;
/// What a swing gives to what it hits, in kilogram metres a second.
const SWING_IMPULSE: f32 = 220.0;
/// Falls shorter than this, such as off a kerb, are no landing.
const LANDING_SECONDS: f32 = 0.25;
const HEALED_PER_SECOND: f32 = 0.02;
/// What is left of the hero's health after a blow, at least.
const LAST_BREATH: f32 = 0.05;
const BLOW: f32 = 0.3;
const THROWN_SPEED: f32 = 6.0;
const THROWN_HEIGHT: f32 = 0.5;
const STATURE: Capsule = Capsule {
    radius: 0.3,
    height: 1.8,
};
const TORCH: Vec3 = vec3(1.0, 0.52, 0.18);

/// The knight the player steers.
pub struct Hero {
    object: ObjectId,
    torch: LightId,
    clips: Clips,
    swing: Strike,
    velocity: Vec2,
    control: Control,
    air_seconds: f32,
    has_landed: bool,
    /// From 0 to 1.
    health: f32,
    pub torch_is_lit: bool,
}

enum Control {
    Steered,
    /// Flies where a blow sent it, until it lands.
    Thrown,
}

/// What the player wants the hero to do.
#[derive(Clone, Copy, Debug, Default)]
pub struct Walk {
    /// Along the ground, at most 1 long.
    pub direction: Vec2,
    pub runs: bool,
    pub jumps: bool,
    pub swings: bool,
}

struct Clips {
    idle: ClipId,
    walk: ClipId,
    run: ClipId,
    jump: ClipId,
    swing: ClipId,
}

#[derive(Debug, thiserror::Error)]
pub enum HeroError {
    #[error("the knight has no animation called {0}")]
    MissingClip(&'static str),
    #[error(transparent)]
    Joint(#[from] JointError),
    #[error(transparent)]
    Body(#[from] BodyError),
}

impl Hero {
    pub fn new(
        world: &mut World,
        knight: &Model,
        model: ModelId,
        position: Vec3,
    ) -> Result<Self, HeroError> {
        let rig = knight.rig().ok_or(HeroError::MissingClip("Idle"))?;
        let clips = Clips::of(rig)?;
        let knight = Object::actor(model).at(position).playing(clips.idle);
        let object = world.spawn(knight);
        world.add_body(object, &Body::Character(STATURE))?;
        let torch = Light::on_joint(world.joint(object, "torch_tip")?)
            .coloured(TORCH)
            .reaching(11.0)
            .with_shadows();
        let blade = Edge {
            joint: world.joint(object, "sword")?,
            region: Region::Box {
                size: vec3(0.2, 0.2, 0.95),
            },
            reach: Vec3::Z * 0.56,
        };
        Ok(Self {
            object,
            swing: Strike::new(object, rig, clips.swing, 0.3..0.62, blade),
            torch: world.add_light(torch),
            clips,
            velocity: Vec2::ZERO,
            control: Control::Steered,
            air_seconds: 0.0,
            has_landed: false,
            health: 1.0,
            torch_is_lit: true,
        })
    }

    pub fn object(&self) -> ObjectId {
        self.object
    }

    pub fn position(&self, world: &World) -> Vec3 {
        let object = world.object(self.object);
        object.map_or(Vec3::ZERO, |object| object.transform.position)
    }

    pub fn teleport(&self, world: &mut World, position: Vec3) {
        if let Some(object) = world.object_mut(self.object) {
            object.teleport(Transform {
                position,
                ..object.transform
            });
        }
    }

    /// Metres a second along the ground.
    pub fn velocity(&self) -> Vec2 {
        self.velocity
    }

    pub fn update(&mut self, world: &mut World, wanted: Walk, tick: &Tick) {
        if let Some(torch) = world.light_mut(self.torch) {
            let burning = 12.0 + 2.0 * flicker(tick.time);
            torch.strength = if self.torch_is_lit { burning } else { 0.0 };
        }
        self.health = (self.health + HEALED_PER_SECOND * tick.seconds).min(1.0);
        if let Control::Steered = self.control {
            self.steer(world, wanted);
        }
        let footing = world.walk(self.object, self.velocity);
        let footing = footing.unwrap_or(Footing::Ground);
        self.feel(footing, tick.seconds);
        if self.swing.is_on(world) {
            return;
        }
        if let Some(object) = world.object_mut(self.object) {
            self.animate(object, footing);
        }
    }

    /// Whether a jump or a fall ended in this update.
    pub fn has_landed(&self) -> bool {
        self.has_landed
    }

    fn feel(&mut self, footing: Footing, seconds: f32) {
        let is_grounded = footing == Footing::Ground;
        self.has_landed = is_grounded && self.air_seconds > LANDING_SECONDS;
        if is_grounded {
            self.control = Control::Steered;
            self.air_seconds = 0.0;
        } else {
            self.air_seconds += seconds;
        }
    }

    fn steer(&mut self, world: &mut World, wanted: Walk) {
        let is_swinging = self.swing.is_on(world);
        let speed = match wanted.runs {
            _ if is_swinging => WALK_SPEED * SWING_SPEED,
            true => RUN_SPEED,
            false => WALK_SPEED,
        };
        self.velocity = self.velocity.lerp(wanted.direction * speed, 0.2);
        if is_swinging {
            return;
        }
        if wanted.direction != Vec2::ZERO
            && let Some(object) = world.object_mut(self.object)
        {
            object.face(self.velocity.extend(0.0));
        }
        if wanted.swings {
            self.swing.begin(world);
        } else if wanted.jumps {
            world.jump(self.object, JUMP_HEIGHT);
        }
    }

    /// Sends what the blade hit flying and tells where it hit.
    pub fn strike(&mut self, world: &mut World) -> Option<Vec3> {
        let forward = world
            .object(self.object)
            .map_or(Vec3::ZERO, |object| object.transform.rotation * Vec3::NEG_Y);
        let impulse = (forward + Vec3::Z * 0.4) * SWING_IMPULSE;
        let hits = self.swing.hits(world);
        if hits.is_empty() {
            return None;
        }
        hits.into_iter().for_each(|hit| world.push(hit, impulse));
        self.swing.place(world)
    }

    pub fn health(&self) -> f32 {
        self.health
    }

    /// Is hurt and flies away from who struck.
    pub fn be_thrown(&mut self, world: &mut World, from: Vec3) {
        let away = (self.position(world) - from).truncate();
        self.velocity = away.normalize_or(Vec2::NEG_Y) * THROWN_SPEED;
        self.control = Control::Thrown;
        self.health = (self.health - BLOW).max(LAST_BREATH);
        world.jump(self.object, THROWN_HEIGHT);
    }

    fn animate(&self, object: &mut Object, footing: Footing) {
        let speed = self.velocity.length();
        let (clip, rate) = match (footing, speed) {
            (Footing::Air, _) => (self.clips.jump, 1.0),
            (_, 0.0..0.2) => (self.clips.idle, 1.0),
            (_, 0.2..2.6) => (self.clips.walk, speed / WALK_CLIP_SPEED),
            _ => (self.clips.run, speed / RUN_CLIP_SPEED),
        };
        object.play(clip);
        object.set_animation_speed(rate);
    }
}

impl Clips {
    fn of(rig: &Rig) -> Result<Self, HeroError> {
        let find = |name| rig.clip(name).ok_or(HeroError::MissingClip(name));
        Ok(Self {
            idle: find("Idle")?,
            walk: find("Walk")?,
            run: find("Run")?,
            jump: find("Jump")?,
            swing: find("Swing")?,
        })
    }
}

fn flicker(time: f32) -> f32 {
    (time * 11.0).sin() * 0.35 + (time * 17.3).sin() * 0.25
}
