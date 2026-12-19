//! Measures a frame with a given number of glyphs, all moving and turning:
//! `cargo run --release -p glyphs --example stress -- 2000000`

use std::error::Error;

use bevy::prelude::*;
use glyphs::offscreen::Offscreen;
use glyphs::prelude::*;

const SIZE: [u32; 2] = [2560, 1440];

#[derive(Settings)]
struct Drift {
    size: CellSize,
}

impl SwarmRule for Drift {
    const SHADER: GlyphShader = shader!("examples/shaders/drift.wgsl");

    fn size(&self) -> CellSize {
        self.size
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let count = match std::env::args().nth(1) {
        Some(count) => count.parse()?,
        None => 1_000_000,
    };
    let mut stage = Offscreen::new(SIZE, "assets", move |app| {
        app.world_mut().spawn(GlyphCamera::default());
        // Fits the screen, so that every glyph is drawn.
        let half = vec3(9.0, 9.0, 1.0);
        let roots = Root::in_box(-half, half, count, 1);
        let size = CellSize::Tiny;
        let mut swarms = app.world_mut().resource_mut::<Swarms>();
        swarms.add(roots, Drift { size });
    })?;
    let timing = stage.measure(400)?;
    println!(
        "{} glyphs: {:.2} ms a frame",
        timing.counts.glyphs, timing.frame
    );
    timing.gpu.iter().for_each(|(part, milliseconds)| {
        println!("  {milliseconds:.2} ms {part}");
    });
    Ok(())
}
