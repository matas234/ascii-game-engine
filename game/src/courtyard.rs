use std::path::{Path, PathBuf};

use engine::app::StageError;
use engine::asset::{AssetError, LevelObject, Marker, PropertyError};
use engine::prelude::*;
use engine::scene::{BodyError, JointError, Sky, TooManyFields, UnknownMaterial};

use crate::bursts::Effects;
use crate::chapel::Chapel;
use crate::dragon::Dragon;
use crate::fields::{Sway, Trampling};
use crate::fox::Fox;
use crate::hero::{Hero, HeroError, Walk};
use crate::hud;
use crate::materials;
use crate::pond::{self, Pond, Wake};
use crate::props::{ABYSS, Props};
use crate::sheet::Sheet;
use crate::swarms::{Embers, Fireflies, Flowers, Grass};
use crate::weather::Weather;

const BLADES_PER_SQUARE_METRE: f32 = 160.0;
const FLOWERS_PER_SQUARE_METRE: f32 = 0.7;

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
    #[error("marker {marker} is wrong")]
    Marker {
        marker: String,
        source: PropertyError,
    },
}

impl Courtyard {
    pub fn start(world: &mut World) -> Result<Self, StageError> {
        Ok(Self::build(world)?)
    }

    fn build(world: &mut World) -> Result<Self, CourtyardError> {
        let level = Level::load(asset("levels/courtyard.blend"))?;
        let everywhere = Area::around(Vec2::ZERO, Vec2::splat(40.0));
        let ripples = world.fields.add(Pond::area(), Pond::waves())?;
        let trampling = world.fields.add(everywhere, Trampling { memory: 0.99 })?;

        materials::add_level_materials(world, ripples);
        build_walls(world, &level)?;
        world.sky = moonlight();
        world.wind = breeze();
        let sway = world.fields.add(everywhere, SPRINGY)?;
        grow_grass(world, &level, trampling, sway);
        grow_flowers(world, &level, trampling, sway);
        light_braziers(world, &level)?;
        release_fireflies(world, find(&level, "Fireflies")?);

        let start = find(&level, "Player start")?.transform.position;
        world.camera.focus = start;
        Ok(Self {
            hero: spawn_hero(world, start)?,
            dragon: Dragon::spawn(world, &level)?,
            fox: Fox::spawn(world)?,
            props: Props::place(world)?,
            start,
            pond: Pond::fill(world, ripples),
            effects: Effects::add(world),
            trampling,
            wake: Wake::every(0.35),
            chapel: Chapel::new(add_zone(world, &level, "Chapel")?),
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

fn build_walls(world: &mut World, level: &Level) -> Result<(), CourtyardError> {
    let passable = &["water", "foliage", "drape"];
    let pieces = world.add_level(level)?;
    pieces.values().try_for_each(|&piece| {
        world.add_body(piece, &Body::Solid { passable })?;
        Ok(())
    })
}

fn spawn_hero(world: &mut World, position: Vec3) -> Result<Hero, CourtyardError> {
    materials::add_knight_materials(world);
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

fn turf_roots(level: &Level, per_square_metre: f32, seed: u64) -> Vec<Root> {
    let roots_on = |object: &LevelObject| {
        let model = &level.models[object.model];
        Root::on_model(model, "turf", &object.transform, per_square_metre, seed)
    };
    level.objects.iter().flat_map(roots_on).collect()
}

fn grow_grass(world: &mut World, level: &Level, trampling: FieldId, sway: FieldId) {
    let grass = Grass {
        trampling,
        sway,
        height: 0.24,
        fresh: vec3(0.16, 0.42, 0.17),
        faded: vec3(0.26, 0.34, 0.24),
        sparse_zoom: 64.0,
        full_zoom: 120.0,
    };
    let roots = turf_roots(level, BLADES_PER_SQUARE_METRE, 1);
    world.swarms.add(roots, grass);
}

fn grow_flowers(world: &mut World, level: &Level, trampling: FieldId, sway: FieldId) {
    let flowers = Flowers {
        trampling,
        sway,
        colour: vec3(0.75, 0.8, 0.66),
        height: 0.32,
        wide: 0.15,
        sparse_zoom: 64.0,
    };
    let places = turf_roots(level, FLOWERS_PER_SQUARE_METRE, 2);
    world.swarms.add(Flowers::roots(places), flowers);
}

fn light_braziers(world: &mut World, level: &Level) -> Result<(), CourtyardError> {
    level.markers_named("Brazier light").try_for_each(|marker| {
        let light = brazier_light(marker).map_err(|source| wrong(marker, source))?;
        world.add_light(light);
        let fire = marker.transform.position - Vec3::Z * 0.5;
        let spread = vec3(0.3, 0.3, 0.1);
        let roots = Root::in_box(fire - spread, fire + spread, 60, 5);
        world.swarms.add(roots, Embers { height: 1.6 });
        Ok(())
    })
}

fn brazier_light(marker: &Marker) -> Result<Light, PropertyError> {
    let properties = &marker.properties;
    Ok(Light::at(marker.transform.position)
        .coloured(properties.colour("colour")?)
        .reaching(properties.number("radius")?)
        .with_strength(properties.number("strength")? * 10.0)
        .with_shadows())
}

fn release_fireflies(world: &mut World, marker: &Marker) {
    let middle = marker.transform.position;
    let reach = vec3(8.0, 8.0, 1.0);
    let roots = Root::in_box(middle - reach, middle + reach, 90, 11);
    let fireflies = Fireflies {
        colour: vec3(0.75, 1.0, 0.25),
        roam: 0.8,
    };
    world.swarms.add(roots, fireflies);
}

pub fn find<'a>(
    level: &'a Level,
    name: &'static str,
) -> Result<&'a Marker, CourtyardError> {
    let marker = level.marker(name);
    marker.ok_or(CourtyardError::MissingMarker(name))
}

pub fn add_zone(
    world: &mut World,
    level: &Level,
    name: &'static str,
) -> Result<ZoneId, CourtyardError> {
    let marker = find(level, name)?;
    let zone = Zone::from_marker(marker).map_err(|source| wrong(marker, source))?;
    Ok(world.add_zone(zone))
}

fn wrong(marker: &Marker, source: PropertyError) -> CourtyardError {
    CourtyardError::Marker {
        marker: marker.name.clone(),
        source,
    }
}

pub fn asset(path: &str) -> PathBuf {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../assets")).join(path)
}
