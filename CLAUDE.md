# Style

Make illegal states unrepresentable. 
Typed errors for expected failures. No unwraps. Keep nesting minimal, return early to keep the happy flow unnested where appropriate. Use pattern matching when its appopriate. Iterator chains over manual loops. Layered structure.
Modules. Keep names descriptive. Comments for math, or the WHY? Never the WHAT, code should answer that.

# What this is

A Rust engine that draws 3D worlds as text, and a demo game on top of it. Read
`docs/DESIGN.md` before changing how things are drawn, and `docs/GUIDE.md` for the API.

# Commands

```sh
cargo fmt                                    # before every commit
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                       # draws real frames, needs a graphics card
cargo run --release -p game
```

To see a change, take a picture and look at it. `--walk` holds keys down meanwhile:

```sh
cargo run --release -p game -- snapshot target/shot.png --at -6,-1.5 --walk 1,0.6 \
    --seconds 1.5 --zoom 100 --size 1280x720
```

To see what a change costs, compare `game benchmark --size 2560x1440` and
`--example stress -- 2000000` before and after. Use release builds. The window's frame
rate is no measure, because the driver caps it.

# Layers

| Folder | Holds |
| --- | --- |
| `engine/src/app` | window, input, clock |
| `engine/src/scene` | what exists: objects, lights, camera, swarms, fields, physics |
| `engine/src/ui` | panels of text over the world: layout, input, painting into cells |
| `engine/src/render` | how it is drawn, and all WGSL of the engine |
| `engine/src/{asset,glyph,material}` | Blender files, the font, shaders and settings |
| `engine_derive` | `#[derive(Settings)]` |
| `game` | the demo. Only uses the engine's public API |
| `attic` | old code kept for reference. Not built |

`scene` and `ui` never touch the GPU. Rapier's types stay inside `scene/physics`.

# What must stay true

- Only glyphs reach the screen, on black.
- The picture reads as ASCII in a terminal first. The strict grid carries the structure,
  and free glyphs are the exception.
- The zoom never changes which glyphs there are or where they are in the world. It only
  magnifies them, as if the camera came closer to a printed page. The game limits how far
  out the camera zooms, so that the smallest glyphs can still be read.
- A still world does not shimmer while the camera pans. The camera and every object snap
  to whole pixels, so new passes must work from the grid's origin, not the screen's.
  `engine/tests/rendering.rs` checks this.
- The CPU does no work per glyph of the world, and no frame waits for data from the GPU.
- Target: 240 frames a second at 2560x1440 with millions of glyphs.

# Traps

- **Linker error LNK1104**: rust-analyzer holds `engine_derive`'s DLL. Build with
  `CARGO_TARGET_DIR=target/agent` instead of stopping it.
- **Ignored tests**: run them by name. Two of them open a window, and a process can open
  only one: `cargo test -p engine --lib -- --ignored blender_tests`.
- **Numbers shared with WGSL**: `GLYPHS_IN_BATCH` in `text_pass.rs`, `PORTRAIT_CAPACITY`
  in `glyph_maker.rs` and `CharacterSet::MAX_LEN` are written again in the shaders.
  Change both.
- **Page and picture**: the hidden render and the glyphs are made on a page that does not
  know of the zoom. Its pixels are not those of the screen. `Placement` leads from one to
  the other, and only the halo and text passes may use it.
- **Panels** are made by updates, so `Offscreen::draw` before the first one shows none.
- **Fields** only advance when a frame is drawn. `Offscreen::update` alone leaves them
  still; `Offscreen::play` draws.
- **Local points**: places near the camera count from `View::origin` in the matrices, items
  and mirrors of a frame. `f32` is too coarse for them far out. Use `View::local`.
- **`.blend` files** are built by the `.py` beside them. Edit the script and run
  `blender --background --factory-startup --python FILE`. First check that the `.blend`
  has no changes of its own in git.
- **glam**: Rapier uses another version, so its vectors are other types. Convert in
  `scene/physics/convert.rs`.

# Git

- Small commits with short, plain subjects. Push only when asked.
- Never commit `REF1.mp4`, `REF2.mp4` and `grass_ref.mp4`. They are reference videos for the look.
