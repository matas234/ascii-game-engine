# Game Engine

A text-first game engine in Rust. It draws free-flowing, multi-colour text on
the GPU, adds a glow effect, and runs a fixed-timestep loop with keyboard and
mouse input.

The engine exists to make one game. Features get added when that game needs
them.

## Layout

- `engine/`: the library. Window, renderer, text, input and timing.
- `game/`: the game. Uses `engine`, plus `rapier2d` for physics.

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

This opens a black window. Text, input and physics are not built yet.

## Development

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Lines are limited to 88 characters (`rustfmt.toml`).

## Decisions

- Text is drawn as MSDF glyphs in GPU shaders, so it stays sharp at any size.
- Glyph outlines come from `ttf-parser`. Distance fields are generated at
  startup from a bundled TTF.
- Physics uses `rapier2d`, stepped at a fixed rate by the engine loop.
- Dense effects are not capped in the engine. Measure first, then cap.
