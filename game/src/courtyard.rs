use std::path::{Path, PathBuf};

use engine::app::StageError;
use engine::asset::{AssetError, ClipId, LevelObject, Marker, PropertyError};
use engine::prelude::*;
use engine::scene::{BodyError, Sky, TooManyFields, UnknownMaterial};

use crate::chapel::Chapel;
use crate::fields::{Ripples, Trampling};
use crate::hero::{Hero, HeroError, Walk};
use crate::materials;
use crate::props::{ABYSS, Props};
use crate::swarms::{Embers, Fireflies, Grass};

const WATER_LEVEL: f32 = -0.1;
const BLADES_PER_SQUARE_METRE: f32 = 9.0;

/// A moonlit courtyard with a chapel, a pond and a dragon.
pub struct Courtyard {
    hero: Hero,
    dragon: Dragon,
    props: Props,
    start: Vec3,
    ripples: FieldId,
    trampling: FieldId,
    /// How far the hero has walked since the last splash, in metres.
    since_splash: f32,
    chapel: Chapel,
    quits: bool,
}

struct Dragon {
    object: ObjectId,
    lair: ZoneId,
    idle: ClipId,
    roar: ClipId,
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
    #[error("the dragon has no animation called {0}")]
    DragonClip(&'static str),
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
        let waves = Ripples {
            stiffness: 0.4,
            damping: 0.994,
            level: 0.004,
        };
        let pond = Area::around(vec2(-4.0, 1.0), Vec2::splat(13.0));
        let everywhere = Area::around(Vec2::ZERO, Vec2::splat(40.0));
        let ripples = world.fields.add(pond, waves)?;
        let trampling = world.fields.add(everywhere, Trampling { memory: 0.99 })?;

        materials::add_level_materials(world, ripples, trampling);
        build_walls(world, &level)?;
        world.sky = moonlight();
        world.wind = vec2(1.1, 0.5);
        grow_grass(world, &level, trampling);
        light_braziers(world, &level)?;
        release_fireflies(world, find(&level, "Fireflies")?);

        let start = find(&level, "Player start")?.transform.position;
        world.camera.focus = start;
        Ok(Self {
            hero: spawn_hero(world, start)?,
            dragon: Dragon::spawn(world, &level)?,
            props: Props::place(world)?,
            start,
            ripples,
            trampling,
            since_splash: 0.0,
            chapel: Chapel::new(add_zone(world, &level, "Chapel")?),
            quits: false,
        })
    }

    /// Puts the hero on the ground somewhere at once, for pictures.
    pub fn place_hero(&self, world: &mut World, at: Vec2) {
        const ABOVE_HEADS: f32 = 2.5;
        let ground = world.cast_ray(at.extend(ABOVE_HEADS), Vec3::NEG_Z, 10.0);
        let position = ground.map_or(at.extend(0.0), |hit| hit.position);
        self.hero.teleport(world, position);
        world.camera.focus = position;
    }

    #[cfg(test)]
    pub fn hero_position(&self, world: &World) -> Vec3 {
        self.hero.position(world)
    }

    #[cfg(test)]
    pub fn hero_is_in_the_chapel(&self, world: &World) -> bool {
        let mut inside = world.objects_in(self.chapel.zone());
        inside.any(|object| object == self.hero.object())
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

    fn splash(&mut self, world: &mut World, tick: &Tick) {
        const STRIDE: f32 = 0.35;
        let position = self.hero.position(world);
        self.since_splash += self.hero.velocity().length() * tick.seconds;
        if position.z > WATER_LEVEL || self.since_splash < STRIDE {
            return;
        }
        self.since_splash = 0.0;
        let stamp = Stamp {
            position: position.truncate(),
            radius: 0.4,
            value: vec4(-0.35, 0.0, 0.0, 0.0),
        };
        world.fields.stamp(self.ripples, stamp);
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
        if self.hero.position(world).z < ABYSS {
            self.hero.teleport(world, self.start);
        }
        self.props.update(world);
        self.trample(world);
        self.splash(world, tick);
        self.dragon.update(world, self.hero.object());
        self.chapel.update(world, self.hero.object());
        self.follow(world);
        turn_and_zoom(&mut world.camera, input, tick);
        self.quits = input.key_pressed(KeyCode::Escape);
    }

    fn overlay(&self, world: &World, overlay: &mut Overlay) {
        self.chapel.greet(world.seconds(), overlay);

        const HINT_SECONDS: f32 = 10.0;
        if world.seconds() > HINT_SECONDS {
            return;
        }
        let hint =
            "WASD walk   Shift run   Space jump   Q E turn   wheel zoom   Esc quit";
        let middle = vec2(overlay.size().x / 2.0, overlay.size().y - 40.0);
        let style = TextStyle {
            colour: Vec3::splat(0.6),
            ..TextStyle::default()
        };
        overlay.centred_text(middle, hint, style);
    }

    fn wants_to_quit(&self) -> bool {
        self.quits
    }
}

impl Dragon {
    fn spawn(world: &mut World, level: &Level) -> Result<Self, CourtyardError> {
        materials::add_dragon_materials(world);
        let dragon = Model::load(asset("models/dragon.blend"))?;
        let clip = |name| {
            let found = dragon.rig().and_then(|rig| rig.clip(name));
            found.ok_or(CourtyardError::DragonClip(name))
        };
        let (idle, roar) = (clip("Idle")?, clip("Roar")?);
        let model = world.add_model(dragon)?;
        let place = find(level, "Dragon")?.transform;
        let object = Object::actor(model).placed(place).playing(idle);
        let object = world.spawn(object);
        world.add_body(object, &Body::Solid { passable: &[] })?;
        Ok(Self {
            object,
            lair: add_zone(world, level, "Dragon's lair")?,
            idle,
            roar,
        })
    }

    fn update(&self, world: &mut World, hero: ObjectId) {
        let is_near = world.objects_in(self.lair).any(|object| object == hero);
        if let Some(object) = world.object_mut(self.object) {
            object.play(if is_near { self.roar } else { self.idle });
        }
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
    use KeyCode::{KeyA, KeyD, KeyS, KeyW, ShiftLeft, Space};
    let keys = input.direction(KeyA, KeyD, KeyS, KeyW);
    let axes = camera.axes();
    let up = axes.forward.truncate().normalize_or_zero();
    Walk {
        direction: axes.right.truncate() * keys.x + up * keys.y,
        runs: input.key_held(ShiftLeft),
        jumps: input.key_pressed(Space),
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

fn grow_grass(world: &mut World, level: &Level, trampling: FieldId) {
    let roots_on = |object: &LevelObject| {
        let model = &level.models[object.model];
        let transform = &object.transform;
        Root::on_model(model, "turf", transform, BLADES_PER_SQUARE_METRE, 1)
    };
    let roots = level.objects.iter().flat_map(roots_on).collect();
    let grass = Grass {
        trampling,
        height: 0.3,
        give: 0.5,
        tip: vec3(0.3, 0.5, 0.12),
    };
    world.swarms.add(roots, grass);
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

fn find<'a>(
    level: &'a Level,
    name: &'static str,
) -> Result<&'a Marker, CourtyardError> {
    let marker = level.marker(name);
    marker.ok_or(CourtyardError::MissingMarker(name))
}

fn add_zone(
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
