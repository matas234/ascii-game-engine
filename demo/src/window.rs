//! Plays the demo in a window.

use std::error::Error;

use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use bevy::window::{PresentMode, PrimaryWindow, WindowMode, WindowResolution};
use glyphs::prelude::*;

use crate::demo::{ASSETS, add_demo};
use crate::journey::Place;

const TITLE: &str = "Courtyard";
const TITLE_REFRESH_SECONDS: f32 = 0.5;

pub fn play() -> Result<AppExit, Box<dyn Error>> {
    let gpu = GlyphGpu::request()?;
    let window = Window {
        title: TITLE.to_owned(),
        resolution: WindowResolution::new(1600, 900),
        // The renderer aims at 240 frames a second and more, which vsync would cap.
        present_mode: PresentMode::AutoNoVsync,
        ..default()
    };
    let plugins = DefaultPlugins
        .set(gpu.render_plugin())
        .set(AssetPlugin {
            file_path: ASSETS.to_owned(),
            ..default()
        })
        .set(WindowPlugin {
            primary_window: Some(window),
            ..default()
        })
        .disable::<LogPlugin>()
        // It would show each frame one frame later.
        .disable::<PipelinedRenderingPlugin>();
    let mut app = App::new();
    app.add_plugins((plugins, GlyphPlugin::new(&gpu)?));
    add_demo(&mut app, Place::Courtyard)?;
    app.add_systems(Update, (quit, toggle_fullscreen, show_frame_rate));
    Ok(app.run())
}

fn quit(keys: Res<ButtonInput<KeyCode>>, mut exit: MessageWriter<AppExit>) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
}

fn toggle_fullscreen(
    keys: Res<ButtonInput<KeyCode>>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
) {
    if !keys.just_pressed(KeyCode::F11) {
        return;
    }
    window.mode = match window.mode {
        WindowMode::Windowed => {
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        }
        _ => WindowMode::Windowed,
    };
}

/// The frames and seconds since the title last changed.
type SinceRefresh = (u32, f32);

fn show_frame_rate(
    time: Res<Time<Real>>,
    mut since: Local<SinceRefresh>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
) {
    let (frames, seconds) = &mut *since;
    *frames += 1;
    *seconds += time.delta_secs();
    if *seconds < TITLE_REFRESH_SECONDS {
        return;
    }
    let milliseconds = *seconds * 1000.0 / *frames as f32;
    let rate = 1000.0 / milliseconds;
    window.title = format!("{TITLE} - {rate:.0} fps  {milliseconds:.2} ms");
    *since = SinceRefresh::default();
}
