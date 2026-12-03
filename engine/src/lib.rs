mod asset;
mod bloom;
mod camera;
pub mod colour;
mod convert;
mod flipbook;
mod font_atlas;
mod frame_renderer;
mod glyph;
mod glyph_pass;
mod gpu;
mod input;
mod occluder_pass;
mod renderer;
mod scene;
mod snapshot;
mod texture_renderer;
mod timing;
mod window;
pub mod world;

use std::time::Duration;

pub use asset::{
    ArtFrame, ArtGlyph, AssetError, FORMAT_VERSION, GlyphArt, centre_bounds,
};
pub use camera::Camera;
pub use convert::{ConvertError, ConvertOptions, Matching, convert_image};
pub use flipbook::Flipbook;
pub use glam;
pub use glyph::Glyph;
pub use image;
pub use input::{Input, KeyCode, MouseButton};
pub use scene::{Occluder, Scene};
pub use snapshot::{measure_frame_time, render_snapshot, save_snapshot};
pub use texture_renderer::TextureRenderer;
pub use wgpu;

/// A game drives the engine: it advances its state, then describes the frame.
pub trait Game {
    /// Runs `Settings::updates_per_second` times a second, whatever the frame
    /// rate, so `step` is always the same.
    fn update(&mut self, step: Duration, input: &Input);
    fn draw(&self, scene: &mut Scene);
}

impl<G: Game + ?Sized> Game for Box<G> {
    fn update(&mut self, step: Duration, input: &Input) {
        (**self).update(step, input);
    }

    fn draw(&self, scene: &mut Scene) {
        (**self).draw(scene);
    }
}

pub struct Settings {
    pub title: String,
    pub vsync: bool,
    pub report_frame_time: bool,
    pub updates_per_second: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            title: "Game".to_owned(),
            vsync: true,
            report_frame_time: false,
            updates_per_second: 60,
        }
    }
}

pub fn run(settings: Settings, game: impl Game + 'static) {
    window::run_window(settings, Box::new(game));
}
