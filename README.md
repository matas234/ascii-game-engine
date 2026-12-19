# Game Engine

A Rust engine for 3D games that look like text in a terminal.

![A knight with a torch wades through a moonlit pond](docs/images/pond.png)

The engine renders a 3D world you never see, then turns its depth, colour and light
into characters. Everything on screen is a glyph on black. Most glyphs sit on a strict
grid; outlines, grass blades and sparks leave it where that helps the shape.

You get:

- **Materials** that decide, in a few lines of WGSL, which character each spot shows
- **Moving effects**: waves around a wader, grass in the wind, splashes, sparks, mirrors,
  glow
- **Light** from a sun and from lamps, with shadows
- **Physics**: solid ground, things to push, characters that walk and
  jump, water to float in, zones that notice who comes in,
  blades and jaws that hit where you see them
- **Blender files** as models and levels, animations and textures included

## Run the demo

You need Windows, [Rust](https://rustup.rs) with the MSVC build tools, and Blender.

```sh
cargo run --release -p game
```

| Key | Does |
| --- | --- |
| W A S D | walk, with Shift to run |
| Space | jump |
| F or left click | swing the sword |
| G | change the wind |
| Q E | turn the camera |
| Mouse wheel | zoom |
| F11 | fullscreen |
| Escape | quit |

Wade into the pond, push the crates or jump on them, look in the chapel's mirror, and go near the
dragon. The door in the small crypt beside the path leads down to a dungeon.

## Write a game

This is a whole game, a dragon that turns. Run it with
`cargo run -p engine --example hello`.

```rust
use engine::prelude::*;

#[derive(Settings)]
struct Scales {
    /// Width of a scale in metres.
    size: f32,
    glow: f32,
}

impl Material for Scales {
    const SHADER: Shader = shader!("examples/shaders/scales.wgsl");

    fn look(&self) -> Look {
        Look::new(CellSize::Small).outlined(Outline::Silhouette)
    }
}

struct Hello {
    dragon: ObjectId,
}

impl Game for Hello {
    fn update(&mut self, world: &mut World, _: &Input, tick: &Tick) {
        if let Some(dragon) = world.object_mut(self.dragon) {
            dragon.transform.rotation *= Quat::from_rotation_z(tick.seconds);
        }
    }
}

fn start(world: &mut World) -> Result<Hello, Box<dyn Error + Send + Sync>> {
    // A model names its materials in Blender; the game says what they do.
    for name in ["scales", "belly", "membrane", "horn", "eye"] {
        let (size, glow) = (0.3, 1.5);
        world.materials.add(name, Scales { size, glow });
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/models/dragon.blend");
    let dragon = world.add_model(Model::load(path)?)?;
    let light = Light::at(vec3(5.0, -6.0, 7.0)).reaching(25.0);
    world.add_light(light.with_strength(6.0));
    world.camera.focus = vec3(0.0, 0.0, 2.0);
    Ok(Hello {
        dragon: world.spawn(Object::actor(dragon)),
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    Ok(engine::run(AppSettings::titled("Hello"), start)?)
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
Blender files and pictures without a window. [docs/DESIGN.md](docs/DESIGN.md) explains
how a frame is drawn and why.

## Speed

Release build at 2560x1440 on an RTX 2070 Super, without a window:

| Scene | Glyphs | Frames a second |
| --- | --- | --- |
| Courtyard | 30,000 | 350 |
| Stress test | 1,000,000 | 368 |
| Stress test | 2,000,000 | 218 |

Measure it yourself:

```sh
cargo run --release -p game -- benchmark --size 2560x1440
cargo run --release -p engine --example stress -- 1000000
```

In a window, the driver may hold frames back to suit the monitor.

## What is missing

- Sound.
- Grass, sparks and other swarms in mirrors.
- A perfectly steady picture while the camera turns. The grid stays in place, but characters
  change as the world moves under it. While panning or zooming, nothing changes.

## Credits

- JetBrains Mono, SIL Open Font License.
- `assets/models/fox.glb` from the Khronos glTF Sample Assets: model by
  PixelMannen (CC0), rigging and animation by tomkranis (CC BY 4.0), glTF
  conversion by @AsoboStudio and @scurest (CC BY 4.0).
