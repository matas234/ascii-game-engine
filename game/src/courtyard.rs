use std::path::{Path, PathBuf};

use engine::app::StageError;
use engine::asset::{AssetError, PropertyError};
use engine::prelude::*;
use engine::scene::{BodyError, JointError, Sky, TooManyFields, UnknownMaterial};

use crate::bursts::Effects;
use crate::chapel::Chapel;
use crate::dragon::Dragon;
use crate::fields::{Sway, Trampling};
use crate::fox::Fox;
use crate::grounds::{self, Bending};
use crate::hero::{Hero, HeroError, Walk};
use crate::hud;
use crate::materials;
use crate::pond::{self, Pond, Wake};
use crate::props::{ABYSS, Props};
use crate::sheet::Sheet;
use crate::weather::Weather;

/// A moonlit courtyard with a chapel, a pond and a dragon.
pub struct Courtyard {
    hero: Hero,
    dragon: Dragon,
    fox: Fox,
    props: Props,
    start: Vec3,
    pond: Pond,
    effects: Effects,
    trampling: FieldId,
    wake: Wake,
    chapel: Chapel,
    sheet: Sheet,
    weather: Weather,
    quits: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum CourtyardError {
    #[error(transparent)]
    Asset(#[from] AssetError),
    #[error(transparent)]
    Material(#[from] UnknownMaterial),
    #[error(transparent)]
    Fields(#[from] TooManyFields),
    #[error(transparent)]
    Hero(#[from] HeroError),
    #[error(transparent)]
    Body(#[from] BodyError),
    #[error(transparent)]
    Joint(#[from] JointError),
    #[error("the dragon has no animation called {0}")]
    DragonClip(&'static str),
    #[error("the fox has no animation called {0}")]
    FoxClip(&'static str),
    #[error("the level has no marker called {0}")]
    MissingMarker(&'static str),
    #[error("the level has no zone called {0}")]
    MissingZone(&'static str),
    #[error("the level is gone already")]
    Gone,
    #[error("marker {marker} is wrong")]
    Marker {
        marker: String,
        source: PropertyError,
    },
}

/// The models of those who live in the courtyard.
struct Animals {
    dragon: Model,
    fox: Model,
}

impl Animals {
    fn load() -> Result<Self, CourtyardError> {
        Ok(Self {
            dragon: Model::load(asset("models/dragon.blend"))?,
            fox: Model::load(asset("models/fox.glb"))?,
        })
    }

    fn spawn(
        &self,
        world: &mut World,
        level: LevelId,
    ) -> Result<(Dragon, Fox), CourtyardError> {
        let dragon = Dragon::spawn(world, &self.dragon, level)?;
        Ok((dragon, Fox::spawn(world, &self.fox)?))
    }
}

impl Courtyard {
    pub fn start(world: &mut World) -> Result<Self, StageError> {
        Ok(Self::build(world)?)
    }

    fn build(world: &mut World) -> Result<Self, CourtyardError> {
        let everywhere = Area::around(Vec2::ZERO, Vec2::splat(40.0));
        let ripples = world.fields.add(Pond::area(), Pond::waves())?;
        let trampling = world.fields.add(everywhere, Trampling { memory: 0.99 })?;
        let sway = world.fields.add(everywhere, SPRINGY)?;
        materials::add_all(world, ripples);
        world.sky = moonlight();
        world.wind = breeze();

        let level = grounds::fill(Bending { trampling, sway })?;
        let start = find(&level, "Player start")?.transform.position;
        let animals = Animals::load()?;
        let id = world.add_level(&level, Vec3::ZERO)?;
        let spawned = world.add_to_level(id, |world| animals.spawn(world, id));
        let (dragon, fox) = spawned.ok_or(CourtyardError::Gone)??;
        let here = world.level(id).ok_or(CourtyardError::Gone)?;
        let chapel = here.zone("Chapel");
        let chapel = chapel.ok_or(CourtyardError::MissingZone("Chapel"))?;
        let props = Props::of(here);
        world.camera.focus = start;
        Ok(Self {
            hero: spawn_hero(world, start)?,
            dragon,
            fox,
            props,
            start,
            pond: Pond::new(world, ripples),
            effects: Effects::add(world),
            trampling,
            wake: Wake::every(0.35),
            chapel: Chapel::new(chapel),
            sheet: Sheet::default(),
            weather: Weather::default(),
            quits: false,
        })
    }

    /// Puts the hero on the ground somewhere at once, for pictures.
    pub fn place_hero(&self, world: &mut World, at: Vec2) {
        const ABOVE_HEADS: f32 = 2.5;
        let ground = world.cast_ray(at.extend(ABOVE_HEADS), Vec3::NEG_Z, 10.0);
        let position = ground.map_or(at.extend(0.0), |hit| hit.position);
        self.hero.teleport(world, position);
        world.teleport_camera(Camera {
            focus: position,
            ..world.camera
        });
    }

    pub fn open_sheet(&mut self) {
        self.sheet.open();
    }

    pub fn open_weather(&mut self) {
        self.weather.open();
    }

    #[cfg(test)]
    pub fn hero_position(&self, world: &World) -> Vec3 {
        self.hero.position(world)
    }

    #[cfg(test)]
    pub fn hero_has_landed(&self) -> bool {
        self.hero.has_landed()
    }

    #[cfg(test)]
    pub fn hero_is_in_the_chapel(&self, world: &World) -> bool {
        let mut inside = world.objects_in(self.chapel.zone());
        inside.any(|object| object == self.hero.object())
    }

    #[cfg(test)]
    pub fn props(&self) -> &Props {
        &self.props
    }

    #[cfg(test)]
    pub fn floating_props(&self, world: &World) -> usize {
        self.props.floating(world)
    }

    fn trample(&self, world: &mut World) {
        let velocity = self.hero.velocity();
        if velocity.length() < 0.2 {
            return;
        }
        let pushed = velocity.normalize() * 0.6;
        let stamp = Stamp {
            position: self.hero.position(world).truncate(),
            radius: 0.45,
            value: vec4(pushed.x, pushed.y, 0.0, 0.0),
        };
        world.fields.stamp(self.trampling, stamp);
    }

    fn wade(&mut self, world: &mut World, tick: &Tick) {
        let position = self.hero.position(world);
        let speed = self.hero.velocity().length();
        let is_due = self.wake.moves(speed * tick.seconds);
        if is_due && position.z < pond::LEVEL {
            self.pond.press(world, position, 0.4, 0.35);
            self.pond.splash(world, position, speed * 0.2);
        }
    }

    fn land(&self, world: &mut World) {
        const LANDING_SPEED: f32 = 4.5;
        if !self.hero.has_landed() {
            return;
        }
        let feet = self.hero.position(world);
        if feet.z < pond::LEVEL {
            self.pond.press(world, feet, 0.6, 0.5);
            self.pond.splash(world, feet, LANDING_SPEED);
        } else {
            self.effects.puff_dust(world, feet);
        }
    }

    fn follow(&self, world: &mut World) {
        let goal = self.hero.position(world) + Vec3::Z;
        world.camera.focus = world.camera.focus.lerp(goal, 0.12);
    }
}

impl Game for Courtyard {
    fn update(&mut self, world: &mut World, input: &Input, tick: &Tick) {
        let wanted = wanted_walk(&world.camera, input);
        self.hero.update(world, wanted, tick);
        if let Some(position) = self.hero.strike(world) {
            self.effects.strike_sparks(world, position);
        }
        if self.hero.position(world).z < ABYSS {
            self.hero.teleport(world, self.start);
        }
        self.props.update(world, &self.pond, tick);
        self.trample(world);
        self.wade(world, tick);
        self.land(world);
        if self.dragon.update(world, self.hero.object()) {
            let from = self.dragon.position(world);
            self.hero.be_thrown(world, from);
        }
        self.fox.update(world);
        self.chapel.update(world, self.hero.object());
        self.follow(world);
        turn_and_zoom(&mut world.camera, input, tick);
        self.quits = input.key_pressed(KeyCode::Escape);
    }

    fn ui(&mut self, world: &mut World, ui: &mut Ui) {
        self.chapel.greet(world.seconds(), ui);
        hud::show(world, &self.hero, ui);
        self.sheet.show(&mut self.hero, ui);
        self.weather.show(&mut world.wind, ui);
    }

    fn wants_to_quit(&self) -> bool {
        self.quits
    }
}

fn spawn_hero(world: &mut World, position: Vec3) -> Result<Hero, CourtyardError> {
    let knight = Model::load(asset("models/knight.blend"))?;
    let model = world.add_model(knight.clone())?;
    Ok(Hero::new(world, &knight, model, position)?)
}

fn wanted_walk(camera: &Camera, input: &Input) -> Walk {
    use KeyCode::{KeyA, KeyD, KeyF, KeyS, KeyW, ShiftLeft, Space};
    let keys = input.direction(KeyA, KeyD, KeyS, KeyW);
    let axes = camera.axes();
    let up = axes.forward.truncate().normalize_or_zero();
    Walk {
        direction: axes.right.truncate() * keys.x + up * keys.y,
        runs: input.key_held(ShiftLeft),
        jumps: input.key_pressed(Space),
        swings: input.key_pressed(KeyF) || input.button_pressed(MouseButton::Left),
    }
}

fn turn_and_zoom(camera: &mut Camera, input: &Input, tick: &Tick) {
    const TURN_SPEED: f32 = 1.2;
    let held = |key| f32::from(input.key_held(key));
    let turn = held(KeyCode::KeyE) - held(KeyCode::KeyQ);
    camera.yaw += turn * TURN_SPEED * tick.seconds;
    if let Projection::Orthographic { pixels_per_metre } = &mut camera.projection {
        let zoomed = *pixels_per_metre * 1.1_f32.powf(input.scroll());
        *pixels_per_metre = zoomed.clamp(24.0, 160.0);
    }
}

fn moonlight() -> Sky {
    Sky {
        sun_direction: vec3(0.35, 0.75, -0.8).normalize(),
        sun_colour: vec3(0.42, 0.55, 0.85),
        ambient: vec3(0.1, 0.13, 0.22),
        ground_ambient: vec3(0.03, 0.03, 0.05),
    }
}

const SPRINGY: Sway = Sway {
    give: 0.2,
    stiffness: 60.0,
    damping: 3.5,
};

fn breeze() -> Wind {
    Wind {
        direction: 5.6,
        strength: 1.8,
        ..Wind::default()
    }
}

pub fn find<'a>(
    level: &'a Level,
    name: &'static str,
) -> Result<&'a Marker, CourtyardError> {
    let marker = level.marker(name);
    marker.ok_or(CourtyardError::MissingMarker(name))
}

pub fn asset(path: &str) -> PathBuf {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../assets")).join(path)
}
