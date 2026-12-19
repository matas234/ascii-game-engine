//! Panels over a dragon that walks in a circle. Needs Blender.
//! `cargo run -p glyphs_ui --example panels`, or with a file name to save a picture.

use std::error::Error;

use bevy::prelude::*;
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use glyphs::offscreen::Offscreen;
use glyphs::prelude::*;
use glyphs_ui::prelude::*;

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets");
const HEAD: Vec3 = vec3(0.0, 0.0, 6.5);

#[derive(Settings)]
struct Scales {
    size: f32,
    glow: f32,
}

impl Material for Scales {
    const SHADER: GlyphShader = shader!("examples/shaders/scales.wgsl");

    fn look(&self) -> Look {
        Look::new(CellSize::Small).outlined(Outline::Silhouette)
    }
}

#[derive(Resource)]
struct Open {
    gear: bool,
    menu: bool,
    walks: bool,
    portrait_turn: f32,
}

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
    stage.play(0.5)?;
    stage.picture()?.save(file)?;
    Ok(AppExit::Success)
}

fn add_game(app: &mut App) {
    for name in ["scales", "belly", "membrane", "horn", "eye"] {
        let (size, glow) = (0.3, 1.5);
        app.add_glyph_material(name, Scales { size, glow });
    }
    app.add_plugins(GlyphUiPlugin)
        .insert_resource(Open {
            gear: true,
            menu: false,
            walks: true,
            portrait_turn: 0.5,
        })
        .add_systems(Startup, spawn_dragon)
        .add_systems(FixedUpdate, walk)
        .add_systems(Update, (show_name, show_gear, show_menu).chain());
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
    commands.spawn(GlyphCamera::default());
}

fn walk(
    mut dragon: Single<&mut Transform, With<GlyphModel>>,
    open: Res<Open>,
    time: Res<Time>,
) {
    if open.walks && !open.menu {
        dragon.rotate_z(time.delta_secs() * 0.5);
        // Models face -y.
        let forward = dragon.rotation * Vec3::NEG_Y;
        dragon.translation += forward * time.delta_secs();
    }
}

fn show_name(dragon: Single<&Transform, With<GlyphModel>>, mut ui: Ui) {
    let name = Panel::hud("name").above(dragon.translation + HEAD);
    ui.panel(name, |ui| ui.text("Old Cinder"));
    ui.panel(Panel::hud("health").shifted(1, 1).wide(24), |ui| {
        ui.meter(Meter::new(0.7).coloured(vec3(0.9, 0.2, 0.15)));
        ui.text("Tab: gear  Escape: menu");
    });
}

fn show_gear(
    dragon: Single<Entity, With<GlyphModel>>,
    mut open: ResMut<Open>,
    mut ui: Ui,
) {
    open.gear ^= !open.menu && ui.input().keys.just_pressed(KeyCode::Tab);
    if !open.gear {
        return;
    }
    let window = Panel::window("Gear")
        .draggable(Anchor::Right)
        .wide(34)
        .closable();
    let shown = ui.panel(window, |ui| {
        let turned = ui.pressable("portrait", |ui, _| {
            let portrait = Portrait::of(*dragon).turned(open.portrait_turn);
            ui.portrait(portrait.wide(30).high(14));
        });
        open.portrait_turn += turned.dragged().x * 0.01;
        ui.rule();
        ui.row(|ui| {
            ui.text("Strength ");
            ui.leader('.');
            ui.text(" 14");
        });
        ui.scroll("items", Stack::column().high(4), |ui| {
            for item in ["Sword", "Torch", "Rope", "Bread", "Map", "Key", "Coin"] {
                if ui.button(item).is_hovered() {
                    ui.tip(|ui| ui.text(format!("An old {item}")));
                }
            }
        });
        ui.toggle("Walk", &mut open.walks);
    });
    open.gear = !shown.is_closed();
}

fn show_menu(
    keys: Res<ButtonInput<KeyCode>>,
    mut open: ResMut<Open>,
    mut exit: MessageWriter<AppExit>,
    mut ui: Ui,
) {
    // Bevy's own input, which lacks Escape when it closed a window.
    open.menu |= keys.just_pressed(KeyCode::Escape);
    if !open.menu {
        return;
    }
    let mut is_resumed = false;
    let shown = ui.panel(Panel::menu("Paused").closable().gap(1), |ui| {
        is_resumed = ui.button("Resume").is_clicked();
        if ui.button("Quit").is_clicked() {
            exit.write(AppExit::Success);
        }
    });
    open.menu = !is_resumed && !shown.is_closed();
}
