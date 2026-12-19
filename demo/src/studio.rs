//! Runs the demo without a window, for pictures, measurements and tests.

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use bevy::input::InputSystems;
use bevy::prelude::*;
use glyphs::offscreen::{Offscreen, OffscreenError};
use glyphs::prelude::*;
use glyphs::scene::TooManyFields;
use glyphs_physics::bevy_rapier3d::prelude::{QueryFilter, ReadRapierContext};
use glyphs_ui::UiSystems;

use crate::demo::{ASSETS, UPDATES_PER_SECOND, add_demo};
use crate::hero::Appear;
use crate::journey::{Here, Journey, Place};
use crate::options::{Action, Shot, Window};
use crate::sheet::Sheet;
use crate::weather::WindWindow;

/// A level that is not in the cache yet has to wait for Blender.
pub const LONGEST_LOAD: Duration = Duration::from_secs(120);

#[derive(Debug, thiserror::Error)]
pub enum StudioError {
    #[error(transparent)]
    Offscreen(#[from] OffscreenError),
    #[error(transparent)]
    Fields(#[from] TooManyFields),
    #[error("the first place cannot be entered; the log says why")]
    Stranded,
    #[error("the first place took longer than {LONGEST_LOAD:?} to load")]
    TooSlow,
    #[error("the hero cannot be placed: {0}")]
    Unplaced(String),
    #[error("cannot save the picture")]
    Save(#[from] glyphs::image::ImageError),
}

/// Keys that count as pressed anew in each frame, as if the player hammered on them.
#[derive(Default, Resource)]
pub struct HeldKeys(pub Vec<KeyCode>);

pub fn snapshot(shot: &Shot, file: &Path) -> Result<(), StudioError> {
    let played = play(shot)?;
    played.picture()?.save(file)?;
    println!("{} glyphs", played.counts()?.glyphs);
    Ok(())
}

pub fn benchmark(shot: &Shot) -> Result<(), StudioError> {
    const FRAMES: u32 = 600;
    let timing = play(shot)?.measure(FRAMES)?;
    let [width, height] = shot.size;
    println!(
        "{width}x{height}, {} glyphs: {:.2} ms a frame, {:.0} a second",
        timing.counts.glyphs,
        timing.frame,
        1000.0 / timing.frame,
    );
    println!("  CPU {:.2} ms", timing.cpu);
    timing.gpu.iter().for_each(|(part, milliseconds)| {
        println!("  GPU {milliseconds:.2} ms {part}");
    });
    Ok(())
}

/// The demo, with everything loaded and no time passed yet.
pub fn set_up(size: [u32; 2], start: Place) -> Result<Offscreen, StudioError> {
    let mut added = Ok(());
    let mut stage = Offscreen::new(size, ASSETS, |app| {
        added = add_demo(app, start);
        app.init_resource::<HeldKeys>().add_systems(
            PreUpdate,
            hold_keys.after(InputSystems).before(UiSystems::TakeInput),
        );
    })?;
    added?;
    wait_for_the_hero(&mut stage)?;
    stage.finish_loading()?;
    Ok(stage)
}

/// Puts the hero on the ground somewhere at once. Comes after the first update, which
/// makes the bodies that the ground consists of.
pub fn place_hero(stage: &mut Offscreen, at: Vec2) -> Result<(), StudioError> {
    let placed = stage.app.world_mut().run_system_cached_with(put_down, at);
    placed.map_err(|error| StudioError::Unplaced(error.to_string()))
}

fn play(shot: &Shot) -> Result<Offscreen, StudioError> {
    let mut stage = set_up(shot.size, shot.place)?;
    let mut seconds = shot.seconds;
    let world = stage.app.world_mut();
    world.resource_mut::<Sheet>().is_open = shot.window == Some(Window::Sheet);
    world.resource_mut::<WindWindow>().is_open = shot.window == Some(Window::Wind);
    if let Some(strength) = shot.wind {
        world.resource_mut::<Wind>().strength = strength;
    }
    for mut camera in world.query::<&mut GlyphCamera>().iter_mut(world) {
        camera.projection = GlyphProjection::Orthographic {
            pixels_per_metre: shot.pixels_per_metre,
        };
    }
    if let Some(at) = shot.at {
        stage.update()?;
        seconds -= 1.0 / UPDATES_PER_SECOND as f32;
        place_hero(&mut stage, at)?;
    }
    stage.app.insert_resource(held_keys(shot));
    stage.play(seconds)?;
    Ok(stage)
}

fn wait_for_the_hero(stage: &mut Offscreen) -> Result<(), StudioError> {
    let start = Instant::now();
    loop {
        stage.draw(1.0)?;
        let world = stage.app.world_mut();
        if world.query::<&Here>().iter(world).count() > 0 {
            return Ok(());
        }
        if !world.resource::<Journey>().is_under_way() {
            return Err(StudioError::Stranded);
        }
        if start.elapsed() > LONGEST_LOAD {
            return Err(StudioError::TooSlow);
        }
        sleep(Duration::from_millis(1));
    }
}

fn put_down(
    In(at): In<Vec2>,
    rapier: ReadRapierContext,
    mut commands: Commands,
) -> Result {
    const ABOVE_HEADS: f32 = 2.5;
    let from = at.extend(ABOVE_HEADS);
    let everything = QueryFilter::default();
    let rapier = rapier.single()?;
    let ground = rapier.cast_ray(from, Vec3::NEG_Z, 10.0, true, everything);
    let height = ground.map_or(0.0, |(_, distance)| ABOVE_HEADS - distance);
    commands.trigger(Appear {
        at: at.extend(height),
    });
    Ok(())
}

fn hold_keys(held: Res<HeldKeys>, mut keys: ResMut<ButtonInput<KeyCode>>) {
    keys.reset_all();
    held.0.iter().for_each(|&key| keys.press(key));
}

fn held_keys(shot: &Shot) -> HeldKeys {
    use KeyCode::{KeyA, KeyD, KeyF, KeyS, KeyW, Space};
    let key = |amount: f32, negative, positive| match amount {
        0.0 => None,
        _ if amount < 0.0 => Some(negative),
        _ => Some(positive),
    };
    let pressed = [key(shot.walk.x, KeyA, KeyD), key(shot.walk.y, KeyS, KeyW)];
    let action = shot.action.map(|action| match action {
        Action::Jump => Space,
        Action::Strike => KeyF,
    });
    HeldKeys(pressed.into_iter().flatten().chain(action).collect())
}
