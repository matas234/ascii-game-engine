mod asset;
mod bloom;
mod camera;
pub mod colour;
mod flipbook;
mod font_atlas;
mod glyph;
mod glyph_pass;
mod gpu;
mod renderer;
mod scene;
mod snapshot;
mod timing;
mod window;

use std::time::Duration;

pub use asset::{ArtFrame, ArtGlyph, AssetError, FORMAT_VERSION, GlyphArt};
pub use camera::Camera;
pub use flipbook::Flipbook;
pub use glam;
pub use glyph::Glyph;
pub use scene::Scene;
pub use snapshot::{measure_frame_time, render_snapshot, save_snapshot};

/// A game drives the engine: it advances its state, then describes the frame.
pub trait Game {
    fn update(&mut self, delta: Duration);
    fn draw(&self, scene: &mut Scene);
}

pub struct Settings {
    pub title: String,
    pub vsync: bool,
    pub report_frame_time: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            title: "Game".to_owned(),
            vsync: true,
            report_frame_time: false,
        }
    }
}

pub fn run(settings: Settings, game: impl Game + 'static) {
    window::run_window(settings, Box::new(game));
}
