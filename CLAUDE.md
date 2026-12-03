# Game engine

A text-first Rust game engine: every on-screen element is a free-floating glyph
with colour and glow. README.md holds the design, the asset format and the
build plan. Read it before working on rendering, assets or the editor.

## Commands

Use the MSVC toolchain. The default GNU toolchain fails on this machine
(`dlltool` not on PATH).

```sh
cargo +stable-x86_64-pc-windows-msvc run -p game
cargo +stable-x86_64-pc-windows-msvc fmt --all
cargo +stable-x86_64-pc-windows-msvc clippy --workspace --all-targets -- -D warnings
cargo +stable-x86_64-pc-windows-msvc test --workspace
```

To check what the engine draws, render a frame with
`cargo +stable-x86_64-pc-windows-msvc run -p game -- --snapshot <path>.png` and
look at the PNG. Never screenshot the desktop: other windows may be in front,
and forcing focus interrupts the user.

## Scope

- Games are 3D models under a fixed, tilted orthographic camera, drawn as
  glyphs fixed to their surfaces. 2D glyph art is for UI, text and hand-drawn
  details.
- Follow the plan in README.md in order and do not start a later step early.
- Do not build the items under "Later" in README.md, such as a perspective
  camera or web support, until a game needs them.

## Rendering rules

Do not trade these away for a shortcut.

- The renderer takes a flat list of glyph instances, plus occluder triangles
  that only hide glyphs. Only glyphs ever reach the screen.
- Glyph positions are x, y, z, with z up. In 2D art, z is the drawing
  layer.
- Rotation is a single angle.
- The glyph shader takes a camera matrix. The camera is orthographic, and
  its pitch tilts it from looking straight down.
- A depth buffer exists from the start.

## Fixed decisions

- Everything a game or asset author writes is Rust or JSON. WGSL stays inside
  the engine's renderer and is never part of a public API.
- Asset files are JSON, with a top-level `version` and a stable `id` per glyph.
  A glyph stores its Unicode character, never a font index.
- World units: 1 unit is one character tall, z is up, and each asset has a
  pivot. 2D art is the world seen from straight above, so its y points up the
  screen.
- Glyphs use premultiplied alpha and are not sorted. Glow is one bloom pass
  over the frame, never a per-glyph halo.
- The editor is a separate native `egui` program. It is not a web app and is
  not built into the game.
- Performance: measure before optimising or capping. Record measurements in
  README.md.

## Code style

- Lines are at most 88 characters (`rustfmt.toml`). rustfmt does not wrap
  comments, so wrap long comments by hand.
- Stable rustfmt collapses runs of blank lines to one. Do not add layout rules
  that need more.
