# Game Engine

A text-first game engine in Rust. Everything on screen is made of glyphs:
characters drawn on the GPU with their own colour, glow, scale and rotation,
placed freely instead of on a grid.

It supports 2D games first. The data and renderer are shaped so 3D can be added
later without a rewrite. Features get added when a game needs them.

## Layout

- `engine/`: the library. Window, renderer, text, input and timing.
- `game/`: a game built on `engine`, using `rapier2d` for physics.
- `editor/` (planned): a separate native program for making glyph art, built
  with `egui`. It uses the engine's built-in features only, not a game's own
  code.

## Requirements

- Rust stable, installed with rustup.
- Windows: the MSVC toolchain with the "Desktop development with C++" build
  tools. The GNU toolchain fails to build the dependencies on this machine
  because `dlltool` is not on PATH. Use the MSVC toolchain with
  `cargo +stable-x86_64-pc-windows-msvc`.

## Run

```sh
cargo run -p game
```

This opens a black window. Glyph rendering, input and physics are not built
yet.

## Development

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Lines are limited to 88 characters (`rustfmt.toml`).

## Assets

An asset is a set of glyphs saved as JSON. No existing ASCII-art format fits:
they all assume a fixed grid and have no glow.

Each glyph has a stable `id`, a Unicode character, a position (x, y, z),
scale, rotation, colour, glow and an optional background fill. Files have a
top-level `version` field.

Coordinates:

- 1 unit is one character tall. The camera decides how many pixels that is, so
  art looks the same at any resolution.
- y points up, as in rapier2d and 3D. The image converter flips images once
  on import.
- Each asset has a pivot. Glyph positions are relative to it, so an NPC with
  its pivot at its feet stands on the ground where it is placed.
- In 2D, z is the drawing layer.

Animation is a list of frames, each with its own duration. Keyframed glyph
properties, interpolated by the engine, come later.

```json
{
  "version": 1,
  "pivot": [0.0, 0.0],
  "frames": [
    { "duration_ms": 150, "glyphs": [
      { "id": 1, "char": "@", "pos": [0.0, 1.0, 0.0], "colour": "#ffcc00", "glow": 0.6 },
      { "id": 2, "char": "/", "pos": [-0.5, 0.0, 0.0], "colour": "#aaaaaa" }
    ]}
  ]
}
```

A command-line converter turns images into glyph art. It picks each character
by how much of the cell it covers and samples the colour.

JSON is the format for now. A compiled binary format can follow if load times
or file sizes call for it.

## Rendering

- Glyphs are MSDF (multi-channel signed distance fields), so they stay sharp
  at any size. Outlines come from `ttf-parser`, and the distance fields are
  generated at startup from a bundled monospace TTF.
- The font must cover printable ASCII, box-drawing (`─│┌┐`), block elements
  (`░▒▓█▀▄`) and symbols such as `≈ · •`.
- The renderer draws a flat list of glyph instances and does not care where
  they came from.
- A camera matrix positions everything. 2D uses an orthographic camera.
- A depth buffer handles layering.
- Glyphs use premultiplied alpha and are not sorted. Sorting is added only if
  overlaps visibly break.
- Glow is one bloom pass over the whole frame, not a halo per glyph, so its
  cost does not grow with the glyph count.

## Plan

1. Glyph renderer: MSDF atlas, instanced glyphs, camera matrix, depth buffer.
2. Bloom glow pass.
3. Fixed timestep and keyboard and mouse input.
4. JSON asset format, loading and flipbook playback.
5. Image-to-glyph converter.
6. Editor.

The first milestone loads a hand-written file of about 50 glyphs, each with
its own position, scale, rotation, colour and glow, and plays a 2-frame
flipbook. It is done when:

- the glyphs read clearly at 12 px and at 64 px,
- the frame time with 30,000 glyphs on screen is measured and written down,
- clippy and the tests pass.

## Later

These wait until a game needs them.

- **Glyph fields** for 3D: points sampled once on a surface, each turned into a
  glyph every frame by rules. The same system covers 3D models, grass, water,
  fire and sky. Density is set per material as a screen-space spacing, and
  points fade in by priority as the camera gets closer, so glyphs do not slide
  across surfaces.
- **Rules** are Rust: a trait with built-in presets such as wave and sway, plus
  custom rules registered by a game. They run on the CPU first, and static
  fields are computed once. A preset can move to the GPU inside the engine
  without changing assets.
- **Materials**: each has its own character set, chosen by light level or ink
  coverage, plus colour, glow and spacing.
- **3D models** come from glTF. A depth pre-pass hides glyphs on the far side
  of a mesh.
- **Web**: the engine can be ported to WebGPU. It is not needed while the
  editor is native.

## Decisions

- Physics uses `rapier2d`, stepped at a fixed rate by the engine loop.
- Dense effects are not capped in the engine. Measure first, then cap.
