use std::collections::HashMap;
use std::error::Error;
use std::path::{Path, PathBuf};

use engine::app::StageError;
use engine::prelude::*;

use crate::bursts::Effects;
use crate::courtyard::Animals;
use crate::error::DemoError;
use crate::fields::{Sway, Trampling};
use crate::grounds::Bending;
use crate::hero::{Hero, Walk};
use crate::hud;
use crate::journey::Journey;
use crate::materials;
use crate::place::{DOORSTEP, Here, Place};
use crate::pond::{self, Pond, Wake};
use crate::props::ABYSS;
#[cfg(test)]
use crate::props::Props;
use crate::sheet::Sheet;
use crate::weather::Weather;

/// A knight in a moonlit courtyard, with a dungeon under it.
pub struct Demo {
    hero: Hero,
    here: Here,
    journey: Journey,
    /// Set on arrival, because the keys that led through a door lead back through the
    /// next one. Lasts until the player lets go of them.
    holds_still: bool,
    /// How the hero left each place.
    memories: HashMap<Place, LevelMemory>,
    animals: Animals,
    pond: Pond,
    effects: Effects,
    bending: Bending,
    wake: Wake,
    sheet: Sheet,
    weather: Weather,
    quits: bool,
}

impl Demo {
    pub fn start(world: &mut World) -> Result<Self, StageError> {
        Ok(Self::build(world)?)
    }

    fn build(world: &mut World) -> Result<Self, DemoError> {
        let everywhere = Area::around(Vec2::ZERO, Vec2::splat(40.0));
        let ripples = world.fields.add(Pond::area(), Pond::waves())?;
        let trampling = world.fields.add(everywhere, Trampling { memory: 0.99 })?;
        let sway = world.fields.add(everywhere, SPRINGY)?;
        let bending = Bending { trampling, sway };
        materials::add_all(world, ripples);
        world.sky = Place::Courtyard.sky();
        world.wind = breeze();

        let level = Place::Courtyard.level(bending)?;
        let animals = Animals::load()?;
        let first = (Place::Courtyard, &level);
        let here = Here::settle(world, first, "Player start", &animals)?;
        world.camera.focus = here.entrance();
        Ok(Self {
            hero: spawn_hero(world, here.entrance())?,
            here,
            journey: Journey::default(),
            holds_still: false,
            memories: HashMap::new(),
            animals,
            pond: Pond::new(world, ripples),
            effects: Effects::add(world),
            bending,
            wake: Wake::every(0.35),
            sheet: Sheet::default(),
            weather: Weather::default(),
            quits: false,
        })
    }

    /// Takes the hero to the door of a place at once, for pictures.
    pub fn visit(&mut self, world: &mut World, place: Place) -> Result<(), DemoError> {
        self.enter(world, place, &place.level(self.bending)?)
    }

    /// Puts the hero on the ground somewhere at once, for pictures.
    pub fn place_hero(&self, world: &mut World, at: Vec2) {
        const ABOVE_HEADS: f32 = 2.5;
        let ground = world.cast_ray(at.extend(ABOVE_HEADS), Vec3::NEG_Z, 10.0);
        self.bring_hero(world, ground.map_or(at.extend(0.0), |hit| hit.position));
    }

    fn bring_hero(&self, world: &mut World, to: Vec3) {
        self.hero.teleport(world, to);
        world.teleport_camera(Camera {
            focus: to,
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
        self.here.is_in_the_chapel(world, self.hero.object())
    }

    #[cfg(test)]
    pub fn props(&self) -> &Props {
        self.here.props()
    }

    #[cfg(test)]
    pub fn floating_props(&self, world: &World) -> usize {
        self.here.props().floating(world)
    }

    #[cfg(test)]
    pub fn place(&self) -> Place {
        self.here.place()
    }

    fn wanted_walk(&mut self, camera: &Camera, input: &Input) -> Walk {
        let wanted = wanted_walk(camera, input);
        self.holds_still &= wanted.direction != Vec2::ZERO;
        match self.holds_still || self.journey.is_under_way() {
            true => Walk::default(),
            false => wanted,
        }
    }

    /// Goes through the door when the hero does, and arrives once the next place has
    /// loaded. Stays here if that fails.
    fn travel(&mut self, world: &mut World, tick: &Tick) {
        if !self.journey.is_under_way()
            && self.here.is_left_by(world, self.hero.object())
        {
            self.journey.begin(self.here.place().beyond(), self.bending);
        }
        let Some((place, level)) = self.journey.arrive(tick.seconds) else {
            return;
        };
        let entered = level.and_then(|level| self.enter(world, place, &level));
        match entered {
            Ok(()) => self.holds_still = true,
            Err(error) => {
                log::error!("cannot enter {place:?}: {}", describe(&error));
            }
        }
    }

    /// Puts another place in the world instead of this one, as the hero left it.
    fn enter(
        &mut self,
        world: &mut World,
        place: Place,
        level: &Level,
    ) -> Result<(), DemoError> {
        let next = Here::settle(world, (place, level), DOORSTEP, &self.animals)?;
        let last = std::mem::replace(&mut self.here, next);
        self.memories.insert(last.place(), last.leave(world));
        if let Some(memory) = self.memories.get(&place) {
            self.here.recall(world, memory);
        }
        world.sky = place.sky();
        self.bring_hero(world, self.here.entrance());
        Ok(())
    }

    fn is_in_the_pond(&self, feet: Vec3) -> bool {
        self.here.place() == Place::Courtyard && feet.z < pond::LEVEL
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
        world.fields.stamp(self.bending.trampling, stamp);
    }

    fn wade(&mut self, world: &mut World, tick: &Tick) {
        let position = self.hero.position(world);
        let speed = self.hero.velocity().length();
        let is_due = self.wake.moves(speed * tick.seconds);
        if is_due && self.is_in_the_pond(position) {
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
        if self.is_in_the_pond(feet) {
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

impl Game for Demo {
    fn update(&mut self, world: &mut World, input: &Input, tick: &Tick) {
        let wanted = self.wanted_walk(&world.camera, input);
        self.hero.update(world, wanted, tick);
        if let Some(position) = self.hero.strike(world) {
            self.effects.strike_sparks(world, position);
        }
        if self.hero.position(world).z < ABYSS {
            self.hero.teleport(world, self.here.entrance());
        }
        self.here.update(world, &mut self.hero, &self.pond, tick);
        if self.here.place() == Place::Courtyard {
            self.trample(world);
        }
        self.wade(world, tick);
        self.land(world);
        self.follow(world);
        turn_and_zoom(&mut world.camera, input, tick);
        self.travel(world, tick);
        self.quits = input.key_pressed(KeyCode::Escape);
    }

    fn ui(&mut self, world: &mut World, ui: &mut Ui) {
        self.here.greet(world.seconds(), ui);
        self.journey.show(ui);
        hud::show(world, &self.hero, ui);
        self.sheet.show(&mut self.hero, ui);
        self.weather.show(&mut world.wind, ui);
    }

    fn wants_to_quit(&self) -> bool {
        self.quits
    }
}

fn spawn_hero(world: &mut World, position: Vec3) -> Result<Hero, DemoError> {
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

/// Pixels to a metre. Glyphs keep their size, so zoomed out any further the hero would
/// have too few of them to read as a figure.
const FARTHEST_ZOOM: f32 = 48.0;
const CLOSEST_ZOOM: f32 = 160.0;

fn turn_and_zoom(camera: &mut Camera, input: &Input, tick: &Tick) {
    const TURN_SPEED: f32 = 1.2;
    let held = |key| f32::from(input.key_held(key));
    let turn = held(KeyCode::KeyE) - held(KeyCode::KeyQ);
    camera.yaw += turn * TURN_SPEED * tick.seconds;
    if let Projection::Orthographic { pixels_per_metre } = &mut camera.projection {
        let zoomed = *pixels_per_metre * 1.1_f32.powf(input.scroll());
        *pixels_per_metre = zoomed.clamp(FARTHEST_ZOOM, CLOSEST_ZOOM);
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

pub fn asset(path: &str) -> PathBuf {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../assets")).join(path)
}

/// An error and everything that caused it.
pub fn describe(error: &dyn Error) -> String {
    let causes = std::iter::successors(error.source(), |&cause| cause.source());
    causes.fold(error.to_string(), |text, cause| format!("{text}: {cause}"))
}
