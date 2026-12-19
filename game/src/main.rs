mod bursts;
mod chapel;
mod courtyard;
mod demo;
#[cfg(test)]
mod demo_tests;
mod dragon;
mod dungeon;
mod error;
mod fields;
mod fox;
mod grounds;
mod hero;
mod hud;
mod journey;
mod level_parts;
mod materials;
mod options;
mod place;
mod pond;
mod props;
mod sheet;
mod strike;
mod studio;
mod swarms;
mod weather;

use std::error::Error;
use std::process::ExitCode;

use engine::app::AppSettings;

use demo::{Demo, describe};
use options::Mode;

fn main() -> ExitCode {
    // Debug builds of wgpu warn about vertex outputs that a pipeline leaves unused.
    let quiet = "warn,wgpu_hal::vulkan::instance=error";
    let default_filter = env_logger::Env::default().default_filter_or(quiet);
    env_logger::Builder::from_env(default_filter).init();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}", describe(error.as_ref()));
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    match options::parse(std::env::args().skip(1))? {
        Mode::Play => {
            engine::run(AppSettings::titled("Courtyard"), Demo::start)?;
        }
        Mode::Snapshot { file, shot } => studio::snapshot(&shot, &file)?,
        Mode::Benchmark(shot) => studio::benchmark(&shot)?,
    }
    Ok(())
}
