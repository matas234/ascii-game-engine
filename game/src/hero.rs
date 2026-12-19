use engine::asset::{ClipId, Model};
use engine::prelude::*;
use engine::scene::{BodyError, LightId, ModelId};

const WALK_SPEED: f32 = 1.9;
const RUN_SPEED: f32 = 4.2;
// How fast the feet move in the clips as made in Blender, in metres a second.
const WALK_CLIP_SPEED: f32 = 0.94;
const RUN_CLIP_SPEED: f32 = 2.84;
const JUMP_HEIGHT: f32 = 1.0;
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
    velocity: Vec2,
}

/// What the player wants the hero to do.
#[derive(Clone, Copy, Debug, Default)]
pub struct Walk {
    /// Along the ground, at most 1 long.
    pub direction: Vec2,
    pub runs: bool,
    pub jumps: bool,
}

struct Clips {
    idle: ClipId,
    walk: ClipId,
    run: ClipId,
    jump: ClipId,
}

#[derive(Debug, thiserror::Error)]
pub enum HeroError {
    #[error("the knight has no animation called {0}")]
    MissingClip(&'static str),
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
        let clips = Clips::of(knight)?;
        let knight = Object::actor(model).at(position).playing(clips.idle);
        let object = world.spawn(knight);
        world.add_body(object, &Body::Character(STATURE))?;
        let torch = Light::on_joint(object, "torch_tip")
            .coloured(TORCH)
            .reaching(11.0)
            .with_shadows();
        Ok(Self {
            object,
            torch: world.add_light(torch),
            clips,
            velocity: Vec2::ZERO,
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
        let speed = if wanted.runs { RUN_SPEED } else { WALK_SPEED };
        self.velocity = self.velocity.lerp(wanted.direction * speed, 0.2);
        if let Some(torch) = world.light_mut(self.torch) {
            torch.strength = 12.0 + 2.0 * flicker(tick.time);
        }
        if wanted.jumps {
            world.jump(self.object, JUMP_HEIGHT);
        }
        let footing = world.walk(self.object, self.velocity);
        let Some(object) = world.object_mut(self.object) else {
            return;
        };
        if wanted.direction != Vec2::ZERO {
            object.face(self.velocity.extend(0.0));
        }
        self.animate(object, footing.unwrap_or(Footing::Ground));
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
    fn of(knight: &Model) -> Result<Self, HeroError> {
        let find = |name| {
            let rig = knight.rig().ok_or(HeroError::MissingClip(name))?;
            rig.clip(name).ok_or(HeroError::MissingClip(name))
        };
        Ok(Self {
            idle: find("Idle")?,
            walk: find("Walk")?,
            run: find("Run")?,
            jump: find("Jump")?,
        })
    }
}

fn flicker(time: f32) -> f32 {
    (time * 11.0).sin() * 0.35 + (time * 17.3).sin() * 0.25
}
