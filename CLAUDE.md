# Style

Make illegal states unrepresentable. Typed errors for expected failures. No unwraps.
Keep nesting minimal, return early to keep the happy flow unnested where appropriate.
Use pattern matching when its appopriate. Iterator chains over manual loops. Layered
structure. Modules. Keep names descriptive. Comments for math, or the WHY? Never the
WHAT, code should answer that.

# What this is

Bevy plugins that draw 3D worlds as text, and a demo game on top of them. Read
`docs/DESIGN.md` before changing how things are drawn, and `docs/GUIDE.md` for the API.

# Commands

```sh
cargo fmt                                    # before every commit
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace -- --test-threads=1   # draws real frames, needs a graphics card
cargo run --release -p demo
```

To see a change, take a picture and look at it. `--walk` holds keys down meanwhile:

```sh
cargo run --release -p demo -- snapshot target/shot.png --at -6,-1.5 --walk 1,0.6 \
    --seconds 1.5 --zoom 100 --size 1280x720
```

To see what a change costs, compare `demo benchmark --size 2560x1440` and
`--example stress -- 2000000` before and after. Use release builds. The window's frame
rate is no measure, because the driver caps it.

# Layers

| Folder | Holds |
| --- | --- |
| `glyphs/src/scene` | what exists: camera, lights, swarms, bursts, fields, wind, mirrors |
| `glyphs/src/render` | how it is drawn, and all WGSL of the engine |
| `glyphs/src/plugin` | reads the ECS, and gives the renderer a `Moment` for each frame |
| `glyphs/src/{glyph,material,model,picture}` | the font, shaders and settings, meshes, flat text |
| `glyphs/src/{blender,level}` | `.blend` files, levels and their memory |
| `glyphs_derive` | `#[derive(Settings)]` |
| `glyphs_ui` | panels of text over the world: layout, input, painting into cells |
| `glyphs_physics` | bodies, characters, water and zones, on `bevy_rapier3d` |
| `demo` | the demo. Only uses the public API of the others |
| `attic` | old code kept for reference. Not built |

`scene` and `glyphs_ui` never touch the GPU. `glyphs` knows neither `glyphs_ui` nor
`glyphs_physics`. Read `docs/BEVY.md` before changing how they plug into Bevy.

# What must stay true

- Only glyphs reach the screen, on black.
- The picture reads as ASCII in a terminal first. The strict grid carries the structure,
  and free glyphs are the exception.
- The zoom never changes the size of glyphs. They may change size for other reasons. The
  game limits how far out the camera zooms, so that things still read.
- A still world does not shimmer while the camera pans. The camera and every object snap
  to whole pixels, so new passes must work from the grid's origin, not the screen's.
  `glyphs/tests/rendering.rs` checks this.
- The CPU does no work per glyph of the world, and no frame waits for data from the GPU.
- Target: 240 frames a second at 2560x1440 with millions of glyphs.

# Traps

- **Linker error LNK1104**: rust-analyzer holds `glyphs_derive`'s DLL. Build with
  `CARGO_TARGET_DIR=target/agent` instead of stopping it.
- **Ignored tests** need Blender: `cargo test --workspace --test rendering --
  --ignored`.
- **`-p` and `--workspace`** can pick other features, and then all of Bevy compiles
  again. Keep to one of them for each target folder.
- **Numbers shared with WGSL**: `GLYPHS_IN_BATCH` in `text_pass.rs`, `PORTRAIT_CAPACITY`
  in `glyph_maker.rs` and `CharacterSet::MAX_LEN` are written again in the shaders.
  Change both.
- **Local points**: places near the camera count from `View::origin` in the matrices,
  items and mirrors of a frame. `f32` is too coarse for them far out. Use `View::local`.
- **`.blend` files** are built by the `.py` beside them. Edit the script and run
  `blender --background --factory-startup --python FILE`. First check that the `.blend`
  has no changes of its own in git.
- **glam**: use the version that Bevy uses, or vectors are other types.

# Git

- Small commits with short, plain subjects. Push only when asked.
- Never commit `REF1.mp4`, `REF2.mp4` and `grass_ref.mp4`. They are reference videos for
  the look.
