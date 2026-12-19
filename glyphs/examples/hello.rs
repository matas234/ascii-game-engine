//! The smallest app: a dragon that turns. Needs Blender.
//! `cargo run -p glyphs --example hello`

use std::error::Error;

use bevy::prelude::*;
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use glyphs::prelude::*;

#[derive(Settings)]
struct Scales {
    /// Width of a scale in metres.
    size: f32,
    glow: f32,
}

impl Material for Scales {
    const SHADER: GlyphShader = shader!("examples/shaders/scales.wgsl");

    fn look(&self) -> Look {
        Look::new(CellSize::Small).outlined(Outline::Silhouette)
    }
}

fn main() -> Result<AppExit, Box<dyn Error>> {
    let gpu = GlyphGpu::request()?;
    let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets");
    let plugins = DefaultPlugins
        .set(gpu.render_plugin())
        .set(AssetPlugin {
            file_path: assets.to_owned(),
            ..default()
        })
        // It would show each frame one frame later.
        .disable::<PipelinedRenderingPlugin>();
    let mut app = App::new();
    app.add_plugins((plugins, GlyphPlugin::new(&gpu)?))
        .add_systems(Startup, spawn_dragon)
        .add_systems(FixedUpdate, turn);
    // A model names its materials in Blender; the app says what they do.
    for name in ["scales", "belly", "membrane", "horn", "eye"] {
        let (size, glow) = (0.3, 1.5);
        app.add_glyph_material(name, Scales { size, glow });
    }
    Ok(app.run())
}

fn spawn_dragon(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn(GlyphModel(assets.load("models/dragon.blend")));
    commands.spawn((
        GlyphLight {
            strength: 6.0,
            radius: 25.0,
            ..default()
        },
        Transform::from_xyz(5.0, -6.0, 7.0),
    ));
    commands.spawn(GlyphCamera {
        focus: vec3(0.0, 0.0, 2.0),
        ..default()
    });
}

fn turn(mut dragons: Query<&mut Transform, With<GlyphModel>>, time: Res<Time>) {
    for mut dragon in &mut dragons {
        dragon.rotate_z(time.delta_secs());
    }
}
