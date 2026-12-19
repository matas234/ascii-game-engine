mod animals;
mod bursts;
mod demo;
#[cfg(test)]
mod demo_tests;
mod fields;
mod hero;
mod hud;
mod journey;
mod materials;
mod models;
mod moves;
mod options;
mod pond;
mod props;
mod sheet;
mod steering;
mod strike;
mod studio;
mod swarms;
mod weather;
mod window;

use std::error::Error;
use std::process::ExitCode;

use bevy::app::{App, AppExit};
use bevy::log::LogPlugin;

use options::Mode;

fn main() -> ExitCode {
    start_logging();
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{}", describe(error.as_ref()));
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode, Box<dyn Error>> {
    match options::parse(std::env::args().skip(1))? {
        Mode::Play => return Ok(exit_code(window::play()?)),
        Mode::Snapshot { file, shot } => studio::snapshot(&shot, &file)?,
        Mode::Benchmark(shot) => studio::benchmark(&shot)?,
    }
    Ok(ExitCode::SUCCESS)
}

fn exit_code(exit: AppExit) -> ExitCode {
    match exit {
        AppExit::Success => ExitCode::SUCCESS,
        AppExit::Error(code) => ExitCode::from(code.get()),
    }
}

/// The plugin logs for the whole program, also when the game runs without a window.
fn start_logging() {
    // Debug builds of wgpu warn about vertex outputs that a pipeline leaves unused.
    App::new().add_plugins(LogPlugin {
        filter: "warn,wgpu_hal::vulkan::instance=error".to_owned(),
        ..LogPlugin::default()
    });
}

/// An error and everything that caused it.
pub fn describe(error: &dyn Error) -> String {
    let causes = std::iter::successors(error.source(), |&cause| cause.source());
    causes.fold(error.to_string(), |text, cause| format!("{text}: {cause}"))
}
