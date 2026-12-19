//! Runs the demo without a window, for pictures and measurements.

use std::path::Path;

use engine::offscreen::{Offscreen, OffscreenError};
use engine::prelude::*;

use crate::demo::Demo;
use crate::error::DemoError;
use crate::options::{Action, Shot, Window};
use crate::place::Place;

#[derive(Debug, thiserror::Error)]
pub enum StudioError {
    #[error(transparent)]
    Offscreen(#[from] OffscreenError),
    #[error(transparent)]
    Demo(#[from] DemoError),
    #[error("cannot save the picture")]
    Save(#[from] engine::image::ImageError),
}

pub fn snapshot(shot: &Shot, file: &Path) -> Result<(), StudioError> {
    let played = play(shot)?;
    played.picture()?.save(file)?;
    println!("{} glyphs", played.counts()?.glyphs);
    Ok(())
}

pub fn benchmark(shot: &Shot) -> Result<(), StudioError> {
    const FRAMES: u32 = 600;
    let timing = play(shot)?.measure(FRAMES, &held_keys(shot))?;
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

fn play(shot: &Shot) -> Result<Offscreen<Demo>, StudioError> {
    let mut stage = Offscreen::new(shot.size, Demo::start)?;
    if shot.place != Place::Courtyard {
        stage.game.visit(&mut stage.world, shot.place)?;
    }
    stage.world.camera.projection = Projection::Orthographic {
        pixels_per_metre: shot.pixels_per_metre,
    };
    if let Some(at) = shot.at {
        stage.game.place_hero(&mut stage.world, at);
    }
    match shot.window {
        Some(Window::Sheet) => stage.game.open_sheet(),
        Some(Window::Wind) => stage.game.open_weather(),
        None => {}
    }
    if let Some(strength) = shot.wind {
        stage.world.wind.strength = strength;
    }
    stage.play(shot.seconds, &held_keys(shot))?;
    Ok(stage)
}

fn held_keys(shot: &Shot) -> Input {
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
    Input::holding(pressed.into_iter().flatten().chain(action))
}
