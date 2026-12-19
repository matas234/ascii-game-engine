# Game Engine

A Rust engine for games that look like text in a terminal. It renders a 3D world
that you never see, then turns depth, colour and light into characters. Only
glyphs reach the screen, on black.

Most of a picture sits on a strict character grid. Outlines, grass blades, sparks
and cloth leave the grid where that helps the shape.

[docs/DESIGN.md](docs/DESIGN.md) explains how a frame is drawn and why.

## Run

```sh
cargo run --release -p game                     # walk around the courtyard
cargo run -p engine --example hello             # the example below
cargo run --release -p engine --example stress -- 1000000
```

In the courtyard, WASD walks, Shift runs, Q and E turn the camera, the wheel zooms,
F11 toggles fullscreen and Escape quits. Wade into the pond, walk through the grass,
stand before the mirror in the chapel, push the crates around, and go near the dragon.

The game also runs without a window:

```sh
cargo run --release -p game -- snapshot pond.png --at -6,-1.5 --walk 1,0.6
cargo run --release -p game -- benchmark --size 2560x1440
```

You need stable Rust and a graphics card with Vulkan, DirectX 12 or Metal.
Loading `.blend` files needs Blender. The engine finds it through the `BLENDER`
variable, then `PATH`, then the newest install, and keeps the exported file in a
cache until the `.blend` changes. `.glb` and `.gltf` files load without Blender.

## A whole game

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

`examples/shaders/scales.wgsl` decides which character each cell shows:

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

Shader mistakes come back as errors that name the file. While a debug build runs,
saving a shader reloads it.

## The parts of the API

| You want | You write | Example |
| --- | --- | --- |
| A surface: stone, scales, water | `Material` | `game/src/materials.rs` |
| Free glyphs: grass, rain, sparks | `SwarmRule` | `game/src/swarms.rs` |
| A simulation: ripples, footprints | `FieldRule` | `game/src/fields.rs` |
| Text over the picture | `Game::overlay` | `game/src/courtyard.rs` |

Each rule is a struct of settings and a WGSL file. `#[derive(Settings)]` writes the
matching WGSL struct, so a shader reads `settings.size` with no binding code.

A material's shader has up to three functions:

- `displace(vertex, settings)` moves vertices, such as a cape in the wind.
- `paint(pixel, settings)` changes colour and normal before lighting.
- `glyph(surface, settings)` picks the character, colour, glow and turn.

A swarm has `place(root, settings)` and `glyph(mote, settings)`. A field has
`step(at, here, settings)`, and games stir it with `world.fields.stamp`.

In WGSL, `'#'` is a character and `" .:-=+*#"` is a ramp from dark to bright. These
helpers cover most needs:

- Characters: `lit`, `shaded`, `pick`, `glyph_of`, `no_glyph`, `is_on_line`,
  `line_character`.
- Light: `light_at`, `openness`, and `trace`, which finds what a ray hits on screen.
- Motion: `wind_at`, `field`, `field_slope`, `noise`, `cloudy_noise`, `random`.

`Look` sets the size of the glyphs, whether they keep to the grid or ride on the
surface, the outline, and whether the surface is a mirror.

## Physics

An object takes part in physics once it has a `Body`:

```rust
world.add_body(wall, &Body::Solid { passable: &["foliage"] })?;
world.add_body(chest, &Body::Moving { shape: Shape::Hull, kilograms: 18.0 })?;
world.add_body(knight, &Body::Character(Capsule { radius: 0.3, height: 1.8 }))?;
```

- `Solid` has the exact triangles of its model. Move the object and the body follows.
- `Moving` falls, tumbles and can be pushed, also by `world.push`.
- `Character` goes where `world.walk(knight, velocity)` takes it. It slides along
  walls, climbs steps up to 0.4 m and slopes up to 50 degrees, and shoves what is in
  its way. Call `walk` in every update, because that also lets it fall.

`world.cast_ray` finds the first body in a direction, `world.touches` lists what began
to touch since the last update, and `world.velocity` tells how fast a body moves.

## Models from Blender

- Name each Blender material after a material the game adds. `.001` endings are
  ignored.
- 1 unit is 1 metre, z is up, and models face -Y.
- Colour comes from the material's base colour and from vertex colours.
- Actions become animation clips.
- A level is one `.blend`. Empties become markers that the game finds by name.

The Python scripts beside the models in `assets/` build them from nothing.

## Speed

Measured at 2560x1440 on an RTX 2070 Super, release build, no window:

| Scene | Glyphs | Frame | Frames a second |
| --- | --- | --- | --- |
| Courtyard, chapel | 29,000 | 2.7 ms | 366 |
| Courtyard, wading | 31,000 | 2.4 ms | 424 |
| Stress | 1,000,000 | 2.7 ms | 368 |
| Stress | 1,500,000 | 3.7 ms | 274 |
| Stress | 2,000,000 | 4.6 ms | 218 |

The stress scene is one swarm of the smallest glyphs, all moving and turning. A
frame holds at most 2,097,152 glyphs.

## Limits

- Textures in models are ignored.
- A model can have one skeleton.
- Mirrors are flat and do not show swarms.
- With `Projection::Perspective`, glyphs shimmer when the camera moves.
- A body keeps the shape it was given, so an animated model collides in its rest pose.
- Water does not lift things, so crates sink.
- The smallest letters are hard to read. They suit texture more than text.

## Work on the engine

```sh
cargo fmt
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p engine -- --ignored               # needs Blender or opens a window
```

`engine/tests/rendering.rs` draws small worlds and compares pixels, so it needs a
graphics card. So does `game/src/courtyard_tests.rs`, which walks the knight through the
level.

The title bar can show fewer frames a second than `game benchmark`, because the driver
may hold finished frames back to suit the monitor. On a 280 Hz G-Sync monitor it stays
at 277.

If rust-analyzer holds `engine_derive`'s DLL and the linker fails with LNK1104, set
`CARGO_TARGET_DIR` to another folder.

`attic/image_converter` holds the old image to glyph converter. It is not built.

## Credits

- JetBrains Mono, SIL Open Font License.
- `assets/models/fox.glb` from the Khronos glTF Sample Assets: model by
  PixelMannen (CC0), rigging and animation by tomkranis (CC BY 4.0), glTF
  conversion by @AsoboStudio and @scurest (CC BY 4.0).
