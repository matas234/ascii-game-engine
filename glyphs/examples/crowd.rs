//! Measures a frame with a given number of walking knights, and saves its picture:
//! `cargo run --release -p glyphs --example crowd -- 100 target/crowd.png`

use std::error::Error;
use std::f32::consts::TAU;

use bevy::gltf::Gltf;
use bevy::prelude::*;
use glyphs::offscreen::{Offscreen, Timing};
use glyphs::prelude::*;

const SIZE: [u32; 2] = [2560, 1440];
const METRES_APART: f32 = 1.5;
const KNIGHT: &str = "models/knight.blend";
const MATERIALS: [&str; 7] = [
    "steel", "cloth", "leather", "sword", "torch", "flame", "cape",
];

#[derive(Settings)]
struct Plain;

impl Material for Plain {
    const SHADER: GlyphShader = shader!("examples/shaders/plain.wgsl");
}

fn main() -> Result<(), Box<dyn Error>> {
    let count = match std::env::args().nth(1) {
        Some(count) => count.parse()?,
        None => 100,
    };
    let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets");
    let mut stage = Offscreen::new(SIZE, assets, |app| {
        let mut materials = app.world_mut().resource_mut::<Materials>();
        MATERIALS.into_iter().for_each(|name| {
            materials.add(name, Plain);
        });
        app.add_systems(
            Startup,
            move |commands: Commands, server: Res<AssetServer>| {
                spawn_crowd(commands, &server, count);
            },
        )
        .add_systems(Update, start_walking);
    })?;
    stage.finish_loading()?;
    stage.play(0.5)?;
    print(count, &stage.measure(400)?);
    if let Some(path) = std::env::args().nth(2) {
        stage.picture()?.save(path)?;
    }
    Ok(())
}

fn spawn_crowd(mut commands: Commands, server: &AssetServer, count: usize) {
    commands.spawn(GlyphCamera::default());
    let knight = server.load(KNIGHT);
    let side = (count as f32).sqrt().ceil() as usize;
    let place = |at: usize| (at as f32 - (side - 1) as f32 / 2.0) * METRES_APART;
    let places = (0..count).map(|number| Transform {
        translation: vec3(place(number % side), place(number / side), 0.0),
        rotation: Quat::from_rotation_z(number as f32 / count as f32 * TAU),
        ..default()
    });
    let knights: Vec<_> = places
        .map(|place| (GlyphModel(knight.clone()), place))
        .collect();
    commands.spawn_batch(knights);
}

fn start_walking(
    mut commands: Commands,
    mut new: Query<(Entity, &mut AnimationPlayer), Added<AnimationPlayer>>,
    files: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let mut clips = files.iter().flat_map(|(_, file)| &file.named_animations);
    let Some((_, walk)) = clips.find(|(name, _)| &***name == "Walk") else {
        return;
    };
    for (number, (entity, mut player)) in new.iter_mut().enumerate() {
        let (graph, node) = AnimationGraph::from_clip(walk.clone());
        player.play(node).repeat().seek_to(number as f32 * 0.07);
        commands
            .entity(entity)
            .insert(AnimationGraphHandle(graphs.add(graph)));
    }
}

fn print(count: usize, timing: &Timing) {
    let glyphs = timing.counts.glyphs;
    let gpu: f32 = timing
        .gpu
        .iter()
        .map(|(_, milliseconds)| milliseconds)
        .sum();
    println!("{count} knights, {glyphs} glyphs");
    println!("  {:.2} ms a frame", timing.frame);
    println!("  {:.2} ms on the CPU", timing.cpu);
    println!("  {gpu:.2} ms on the GPU");
}
