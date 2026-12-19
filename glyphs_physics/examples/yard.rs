//! A knight in a yard with steps, crates, a pond and a pressure plate. Needs Blender.
//! WASD walks, Shift runs, Space jumps, E swings the sword, T goes back to the start.
//! `cargo run -p glyphs_physics --example yard`, or with a file name to save a picture.

use std::error::Error;
use std::f32::consts::FRAC_PI_2;
use std::time::Duration;

use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use glyphs::Joints;
use glyphs::offscreen::Offscreen;
use glyphs::prelude::*;
use glyphs_physics::bevy_rapier3d::prelude::ExternalImpulse;
use glyphs_physics::{
    Body, Character, Crossing, Footing, GlyphPhysicsPlugin, Inside, PhysicsSystems,
    Region, Shape, Walk, Water, Way, Zone,
};

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets");
const START: Vec3 = vec3(0.0, 0.0, 0.5);
const SOLID: Body = Body::Solid { passable: &[] };
const CLIPS: [&str; 5] = ["Idle", "Walk", "Run", "Jump", "Swing"];
const WATER_LEVEL: f32 = -0.15;
const PLATE: Vec3 = vec3(0.0, -4.0, 0.0);
/// What the sword gives to what it hits, in kilogram metres a second.
const BLOW: f32 = 120.0;

#[derive(Settings)]
struct Tinted {
    tint: Vec3,
}

impl Material for Tinted {
    const SHADER: GlyphShader = shader!("examples/shaders/tinted.wgsl");

    fn look(&self) -> Look {
        Look::new(CellSize::Small).outlined(Outline::Silhouette)
    }
}

#[derive(Component)]
struct Hero;

#[derive(Component)]
struct Armed;

#[derive(Component)]
struct Blade;

/// Shines while something stands on the plate.
#[derive(Component)]
struct Lamp;

/// The nodes of `CLIPS`.
#[derive(Component)]
struct Moves(Vec<AnimationNodeIndex>);

fn main() -> Result<AppExit, Box<dyn Error>> {
    match std::env::args().nth(1) {
        Some(file) => save_picture(&file),
        None => play(),
    }
}

fn play() -> Result<AppExit, Box<dyn Error>> {
    let gpu = GlyphGpu::request()?;
    let plugins = DefaultPlugins
        .set(gpu.render_plugin())
        .set(AssetPlugin {
            file_path: ASSETS.to_owned(),
            ..default()
        })
        // It would show each frame one frame later.
        .disable::<PipelinedRenderingPlugin>();
    let mut app = App::new();
    app.add_plugins((plugins, GlyphPlugin::new(&gpu)?));
    add_game(&mut app);
    Ok(app.run())
}

fn save_picture(file: &str) -> Result<AppExit, Box<dyn Error>> {
    let mut stage = Offscreen::new([1280, 720], ASSETS, add_game)?;
    stage.finish_loading()?;
    stage.play(3.0)?;
    stage.picture()?.save(file)?;
    Ok(AppExit::Success)
}

fn add_game(app: &mut App) {
    let knight = [
        "steel", "cloth", "leather", "sword", "torch", "flame", "cape",
    ];
    for name in knight.into_iter().chain(["wood", "iron"]) {
        app.add_glyph_material(name, Tinted { tint: Vec3::ONE });
    }
    for (name, tint) in [
        ("stone", vec3(0.45, 0.45, 0.5)),
        ("plate", vec3(0.9, 0.6, 0.2)),
        ("water", vec3(0.15, 0.4, 0.8)),
    ] {
        app.add_glyph_material(name, Tinted { tint });
    }
    app.add_plugins(GlyphPhysicsPlugin)
        .insert_resource(Time::<Fixed>::from_hz(60.0))
        .insert_resource(Sky {
            sun_colour: Vec3::splat(0.3),
            ..default()
        })
        .add_systems(Startup, (spawn_yard, spawn_props, spawn_hero))
        .add_systems(Update, (arm, learn_moves, steer, animate).chain())
        .add_systems(
            FixedUpdate,
            (turn, hit, light_lamp, follow).after(PhysicsSystems::Step),
        );
}

/// Adds boxes, each with its middle and size.
struct Builder<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
}

impl Builder<'_, '_, '_> {
    fn add(&mut self, material: &str, middle: Vec3, size: Vec3) -> EntityCommands<'_> {
        let mesh = self.meshes.add(Cuboid::from_size(size));
        self.commands.spawn((
            GridRole::Scenery,
            Mesh3d(mesh),
            GlyphMaterial(material.to_owned()),
            Transform::from_translation(middle),
        ))
    }

    fn add_solid(&mut self, middle: Vec3, size: Vec3) -> EntityCommands<'_> {
        let mut thing = self.add("stone", middle, size);
        thing.insert(SOLID);
        thing
    }
}

/// The ground lies around a pond that is six metres wide and a metre and a half deep.
fn spawn_yard(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mut yard = Builder {
        commands: &mut commands,
        meshes: &mut meshes,
    };
    yard.add_solid(vec3(4.0, 0.0, -0.5), vec3(16.0, 24.0, 1.0));
    yard.add_solid(vec3(-11.0, 0.0, -0.5), vec3(2.0, 24.0, 1.0));
    yard.add_solid(vec3(-7.0, 7.5, -0.5), vec3(6.0, 9.0, 1.0));
    yard.add_solid(vec3(-7.0, -7.5, -0.5), vec3(6.0, 9.0, 1.0));
    yard.add_solid(vec3(-7.0, 0.0, -2.0), vec3(8.0, 8.0, 1.0));
    for step in 0..5 {
        let height = 0.3 * (step + 1) as f32;
        let middle = vec3(4.0, 4.0 + step as f32 * 0.8, height / 2.0);
        yard.add_solid(middle, vec3(3.0, 0.8, height));
    }
    yard.add_solid(vec3(0.0, 6.0, 0.45), vec3(2.0, 2.0, 0.9));
    yard.add_solid(vec3(8.0, -2.0, 0.6), vec3(3.0, 6.0, 0.2))
        .insert(Transform {
            rotation: Quat::from_rotation_x(0.35),
            translation: vec3(8.0, -2.0, 0.6),
            ..default()
        });
    let surface = vec3(-7.0, 0.0, WATER_LEVEL);
    yard.add("water", surface, vec3(6.0, 6.0, 0.01))
        .insert(Water {
            size: Vec2::splat(6.0),
            swell: 0.05,
        });
    let size = vec3(2.0, 2.0, 1.0);
    yard.add("plate", PLATE, vec3(2.0, 2.0, 0.04))
        .insert(Zone::new(Region::Box { size }));
}

fn spawn_props(mut commands: Commands, assets: Res<AssetServer>) {
    let mut add = |file: &'static str, at: Vec3, kilograms: f32| {
        let shape = Shape::Hull;
        commands.spawn((
            GlyphModel(assets.load(file)),
            Body::Moving { shape, kilograms },
            Transform::from_translation(at),
        ));
    };
    for height in 0..3 {
        let at = vec3(3.0, -2.0, height as f32 * 1.05);
        add("models/crate.blend", at, 30.0);
    }
    add("models/crate.blend", vec3(-6.0, 1.0, 2.0), 120.0);
    add("models/crate.blend", vec3(-8.0, -1.0, 3.0), 60.0);
    add("models/barrel.blend", vec3(-7.0, 2.0, 2.5), 50.0);
}

fn spawn_hero(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        Hero,
        GlyphModel(assets.load("models/knight.blend")),
        Character {
            radius: 0.3,
            height: 1.8,
        },
        Transform::from_translation(START),
    ));
    let lamp = GlyphLight {
        colour: vec3(0.5, 1.0, 0.6),
        strength: 0.0,
        ..default()
    };
    commands.spawn((
        Lamp,
        lamp,
        Transform::from_translation(PLATE + Vec3::Z * 2.5),
    ));
    commands.spawn(GlyphCamera::default());
}

/// Puts a light on the torch and a zone along the blade, once the knight is loaded.
fn arm(
    mut commands: Commands,
    unarmed: Query<Entity, (With<Hero>, Without<Armed>)>,
    joints: Joints,
) {
    for hero in &unarmed {
        let torch = joints.find(hero, "torch_tip");
        let sword = joints.find(hero, "sword");
        let (Ok(torch), Ok(sword)) = (torch, sword) else {
            continue;
        };
        let light = GlyphLight {
            colour: vec3(1.0, 0.52, 0.18),
            strength: 3.0,
            radius: 11.0,
            casts_shadows: true,
        };
        commands.spawn((light, ChildOf(torch)));
        let size = vec3(0.2, 0.95, 0.2);
        let blade = Zone::new(Region::Box { size });
        let along = Transform::from_xyz(0.0, 0.56, 0.0);
        commands.spawn((Blade, blade, along, ChildOf(sword)));
        commands.entity(hero).insert(Armed);
    }
}

fn learn_moves(
    mut commands: Commands,
    new: Query<Entity, Added<AnimationPlayer>>,
    hero: Single<&GlyphModel, With<Hero>>,
    files: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let Some(file) = files.get(&hero.0) else {
        return;
    };
    for player in &new {
        let clips = CLIPS
            .iter()
            .filter_map(|&name| file.named_animations.get(name));
        let (graph, nodes) = AnimationGraph::from_clips(clips.cloned());
        commands.entity(player).insert((
            AnimationGraphHandle(graphs.add(graph)),
            AnimationTransitions::new(),
            Moves(nodes),
        ));
    }
}

fn steer(
    hero: Single<(&mut Walk, &mut Transform, &mut PreviousTransform), With<Hero>>,
    camera: Single<&GlyphCamera>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    let (mut walk, mut transform, mut previous) = hero.into_inner();
    let axis = |more, less| {
        f32::from(u8::from(keys.pressed(more)))
            - f32::from(u8::from(keys.pressed(less)))
    };
    let forward = Vec2::from_angle(camera.yaw);
    let wanted = forward * axis(KeyCode::KeyW, KeyCode::KeyS)
        - forward.perp() * axis(KeyCode::KeyD, KeyCode::KeyA);
    let speed = if keys.pressed(KeyCode::ShiftLeft) {
        4.5
    } else {
        2.0
    };
    walk.velocity = wanted.normalize_or_zero() * speed;
    if keys.just_pressed(KeyCode::Space) {
        walk.jump(1.2);
    }
    if keys.just_pressed(KeyCode::KeyT) {
        transform.translation = START;
        previous.0 = None;
    }
}

fn animate(
    walk: Single<&Walk, With<Hero>>,
    player: Single<(&mut AnimationPlayer, &mut AnimationTransitions, &Moves)>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    let (mut player, mut transitions, Moves(nodes)) = player.into_inner();
    let &[idle, stroll, run, jump, swing] = nodes.as_slice() else {
        return;
    };
    let blend = Duration::from_millis(120);
    if keys.just_pressed(KeyCode::KeyE) {
        transitions.play(&mut player, swing, blend).replay();
        return;
    }
    if is_swinging(&player, swing) {
        return;
    }
    let next = match (walk.footing(), walk.velocity.length()) {
        (Footing::Air, _) => jump,
        (Footing::Ground, 0.0) => idle,
        (Footing::Ground, speed) if speed < 3.0 => stroll,
        (Footing::Ground, _) => run,
    };
    if transitions.get_main_animation() != Some(next) {
        let playing = transitions.play(&mut player, next, blend);
        if next != jump {
            playing.repeat();
        }
    }
}

fn is_swinging(player: &AnimationPlayer, swing: AnimationNodeIndex) -> bool {
    let playing = player.animation(swing);
    playing.is_some_and(|playing| !playing.is_finished())
}

fn turn(hero: Single<(&Walk, &mut Transform), With<Hero>>, time: Res<Time>) {
    let (walk, mut transform) = hero.into_inner();
    if walk.velocity == Vec2::ZERO {
        return;
    }
    // Models face -y.
    let goal = Quat::from_rotation_z(walk.velocity.to_angle() + FRAC_PI_2);
    let share = 1.0 - (-12.0 * time.delta_secs()).exp();
    transform.rotation = transform.rotation.slerp(goal, share);
}

fn hit(
    mut commands: Commands,
    mut crossings: MessageReader<Crossing>,
    blade: Single<Entity, With<Blade>>,
    hero: Single<&Transform, With<Hero>>,
    player: Single<(&AnimationPlayer, &Moves)>,
    places: Query<(&Transform, &Body)>,
) {
    let (player, Moves(nodes)) = *player;
    let swings = nodes
        .last()
        .is_some_and(|&swing| is_swinging(player, swing));
    let entered = crossings.read().filter(|crossing| {
        swings && crossing.zone == *blade && crossing.way == Way::In
    });
    for crossing in entered {
        if let Ok((place, Body::Moving { .. })) = places.get(crossing.thing) {
            let away = (place.translation - hero.translation).normalize_or_zero();
            let up_and_away = (away + Vec3::Z).normalize_or_zero();
            commands.entity(crossing.thing).insert(ExternalImpulse {
                impulse: up_and_away * BLOW,
                torque_impulse: Vec3::ZERO,
            });
        }
    }
}

fn light_lamp(
    plate: Single<&Inside, Without<Blade>>,
    mut lamp: Single<&mut GlyphLight, With<Lamp>>,
) {
    let is_pressed = plate.iter().next().is_some();
    lamp.strength = if is_pressed { 6.0 } else { 0.0 };
}

fn follow(
    hero: Single<&Transform, With<Hero>>,
    mut camera: Single<&mut GlyphCamera>,
    time: Res<Time>,
) {
    let goal = hero.translation + Vec3::Z;
    let share = 1.0 - (-6.0 * time.delta_secs()).exp();
    camera.focus = camera.focus.lerp(goal, share);
}
