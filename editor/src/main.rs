mod app;
mod brush;
mod canvas;
mod document;
mod history;
mod mirror;
mod panels;
mod picking;
#[cfg(test)]
mod test_frames;
mod transform;

use std::path::PathBuf;

use eframe::egui;

use crate::app::EditorApp;

fn main() -> eframe::Result {
    let path = std::env::args_os().nth(1).map(PathBuf::from);
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_title("Glyph editor")
            .with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Glyph editor",
        options,
        Box::new(|context| Ok(Box::new(EditorApp::new(context, path)))),
    )
}
