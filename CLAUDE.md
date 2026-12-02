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

- Build 2D only. Follow the plan in README.md in order and do not start a later
  step early.
- Do not build glyph fields, materials, rules, glTF, 3D or web support until a
  game needs them. They are recorded in README.md under "Later".

## Keep 3D possible

These choices are cheap now and avoid a rewrite later. Do not trade them away
for a 2D shortcut.

- The renderer takes a flat list of glyph instances and nothing else.
- Glyph positions are x, y, z. In 2D, z is the drawing layer.
- Rotation is a single angle.
- The glyph shader takes a camera matrix. 2D uses an orthographic camera.
- A depth buffer exists from the start.

## Fixed decisions

- Everything a game or asset author writes is Rust or JSON. WGSL stays inside
  the engine's renderer and is never part of a public API.
- Asset files are JSON, with a top-level `version` and a stable `id` per glyph.
  A glyph stores its Unicode character, never a font index.
- World units: 1 unit is one character tall, y points up, and each asset has a
  pivot.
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
