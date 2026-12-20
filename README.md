# Game Engine

Bevy plugins for 3D games that look like text in a terminal.

![A knight with a torch wades through a moonlit pond](docs/images/pond.png)

They render a 3D world you never see, then turn its depth, colour and light into
characters. Everything on screen is a glyph on black. Most glyphs sit on a strict grid;
outlines, grass blades and sparks leave it where that helps the shape.

You get:

- **Materials** that decide, in a few lines of WGSL, which character each spot shows
- **Moving effects**: waves around a wader, grass in the wind, splashes, sparks,
  mirrors, glow
- **Light** from a sun and from lamps, with shadows
- **Physics**: solid ground, things to push, characters that walk and
  jump, water to float in, zones that notice who comes in,
  blades and jaws that hit where you see them
- **Blender files** as models and levels, animations and textures included
- **Panels** of text: health, menus, windows to drag, portraits in 3D

Everything else is Bevy's.

## Run the demo

You need Windows, [Rust](https://rustup.rs) with the MSVC build tools, and Blender.

```sh
cargo run --release -p demo
```

| Key | Does |
| --- | --- |
| W A S D | walk, with Shift to run |
| Space | jump |
| F or left click | swing the sword |
| C | show the hero's sheet |
| G | change the wind |
| Q E | turn the camera |
| Mouse wheel | zoom |
| F11 | fullscreen |
| Escape | quit |

Wade into the pond, push the crates or jump on them, look in the chapel's mirror, and go
near the dragon. The door in the small crypt beside the path leads down to a dungeon.

## Write a game

A game is a Bevy app with `GlyphPlugin`. This is a whole one, a dragon that turns. Run
it with `cargo run -p glyphs --example hello`.

```rust
use std::error::Error;

use bevy::prelude::*;
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use glyphs::prelude::*;

#[derive(Settings)]
struct Scales {
    /// Width of a scale in metres.
    size: f32,
    glow: f32,
}

impl Material for Scales {
    const SHADER: GlyphShader = shader!("examples/shaders/scales.wgsl");

    fn look(&self) -> Look {
        Look::new(CellSize::Small).outlined(Outline::Silhouette)
    }
}

fn main() -> Result<AppExit, Box<dyn Error>> {
    let gpu = GlyphGpu::request()?;
    let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets");
    let plugins = DefaultPlugins
        .set(gpu.render_plugin())
        .set(AssetPlugin {
            file_path: assets.to_owned(),
            ..default()
        })
        // It would show each frame one frame later.
        .disable::<PipelinedRenderingPlugin>();
    let mut app = App::new();
    app.add_plugins((plugins, GlyphPlugin::new(&gpu)?))
        .add_systems(Startup, spawn_dragon)
        .add_systems(FixedUpdate, turn);
    // A model names its materials in Blender; the app says what they do.
    for name in ["scales", "belly", "membrane", "horn", "eye"] {
        let (size, glow) = (0.3, 1.5);
        app.add_glyph_material(name, Scales { size, glow });
    }
    Ok(app.run())
}

fn spawn_dragon(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn(GlyphModel(assets.load("models/dragon.blend")));
    commands.spawn((
        GlyphLight {
            strength: 6.0,
            radius: 25.0,
            ..default()
        },
        Transform::from_xyz(5.0, -6.0, 7.0),
    ));
    commands.spawn(GlyphCamera {
        focus: vec3(0.0, 0.0, 2.0),
        ..default()
    });
}

fn turn(mut dragons: Query<&mut Transform, With<GlyphModel>>, time: Res<Time>) {
    for mut dragon in &mut dragons {
        dragon.rotate_z(time.delta_secs());
    }
}
```

Its shader picks the characters:

```wgsl
fn glyph(surface: Surface, settings: Settings) -> Glyph {
    let scale = fract(surface.uv / settings.size) * 2.0 - 1.0;
    if length(scale) > 1.0 {
        return lit(select(')', '(', scale.x < 0.0), surface);
    }
    var result = shaded(" .:-co8@", surface);
    result.colour *= settings.glow;
    return result;
}
```

[docs/GUIDE.md](docs/GUIDE.md) covers the rest: materials, swarms, fields, physics,
panels, Blender files and pictures without a window. [docs/DESIGN.md](docs/DESIGN.md)
explains how a frame is drawn and why.

## Speed

Release build at 2560x1440 on an RTX 2070 Super, without a window:

| Scene | Glyphs | Frames a second |
| --- | --- | --- |
| Courtyard | 39,000 | 355 |
| Stress test | 1,000,000 | 300 |
| Stress test | 2,000,000 | 181 |

Measure it yourself:

```sh
cargo run --release -p demo -- benchmark --size 2560x1440
cargo run --release -p glyphs --example stress -- 1000000
```

In a window, the driver may hold frames back to suit the monitor.

## What is missing

- Sound. Bevy's audio is turned off in this workspace.
- Grass, sparks and other swarms in mirrors.
- A perfectly steady picture while the camera turns or zooms. The grid stays in place,
  but characters change as the world moves under it. While panning, nothing changes.

## Credits

- JetBrains Mono, SIL Open Font License.
- `assets/models/fox.glb` from the Khronos glTF Sample Assets: model by
  PixelMannen (CC0), rigging and animation by tomkranis (CC BY 4.0), glTF
  conversion by @AsoboStudio and @scurest (CC BY 4.0).
