//! Measures a frame with a given number of glyphs, all moving and turning:
//! `cargo run --release --example stress -- 2000000`

use std::error::Error;

use engine::offscreen::Offscreen;
use engine::prelude::*;

const SIZE: [u32; 2] = [2560, 1440];

struct Still;

impl Game for Still {
    fn update(&mut self, _: &mut World, _: &Input, _: &Tick) {}
}

#[derive(Settings)]
struct Drift {
    size: CellSize,
}

impl SwarmRule for Drift {
    const SHADER: Shader = shader!("examples/shaders/drift.wgsl");

    fn size(&self) -> CellSize {
        self.size
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let count = match std::env::args().nth(1) {
        Some(count) => count.parse()?,
        None => 1_000_000,
    };
    let mut stage = Offscreen::new(SIZE, move |world| {
        // Fits the screen, so that every glyph is drawn.
        let half = vec3(9.0, 9.0, 1.0);
        let roots = Root::in_box(-half, half, count, 1);
        let size = CellSize::Tiny;
        world.swarms.add(roots, Drift { size });
        Ok(Still)
    })?;
    let timing = stage.measure(400, &Input::default())?;
    println!(
        "{} glyphs: {:.2} ms a frame",
        timing.counts.glyphs, timing.frame
    );
    timing.gpu.iter().for_each(|(part, milliseconds)| {
        println!("  {milliseconds:.2} ms {part}");
    });
    Ok(())
}
