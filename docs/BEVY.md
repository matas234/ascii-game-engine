# Moving to Bevy

The engine becomes two Bevy plugins: a renderer that draws 3D worlds as text, and a UI
made of character cells. Bevy takes over everything else. The game is written on top.

Checked against the source of Bevy 0.20.1 and bevy_rapier3d 0.37.0. The phase 1
prototype met its limits, so the move goes on.

## What goes where

| Today | After |
| --- | --- |
| `render`, `glyph`, `material`, WGSL | Stay. Read ECS data instead of `World` |
| `ui` | Stays. Reads Bevy's input |
| `scene`: swarms, bursts, fields, wind, mirrors | Stay, as components and resources |
| `scene`: camera | Its maths stays. The camera becomes an entity |
| `scene`: objects, transforms, levels | Bevy entities, `Transform`, parents and children |
| `scene/physics` | `bevy_rapier3d`. Water and zones are ported on top |
| `asset` | `bevy_gltf` and `bevy_animation`. The Blender export step stays |
| `app`: window, input, clock | Bevy. Deleted |
| `offscreen` | A Bevy app without a window, for the same tests and tools |

```
glyphs          the renderer plugin: materials, swarms, bursts, fields, models
glyphs_derive   #[derive(Settings)]
glyphs_ui       the panel plugin. Depends on glyphs
glyphs_physics  bodies, characters, water and zones. Depends on glyphs
game            the game
```

`render` reads types from `ui` today. That turns around: the flat picture of the panels
(`UiPicture`, `UiGlyph`, `Rect`, placed portraits) moves into `glyphs`, and `glyphs_ui`
fills it in.

## What the game will look like

`glyphs/examples/hello.rs` is the smallest app. A game looks like this:

```rust
fn main() -> Result<AppExit, Box<dyn Error>> {
    let gpu = GlyphGpu::request()?;
    let plugins = DefaultPlugins.set(gpu.render_plugin());
    Ok(App::new()
        .add_plugins((plugins, GlyphPlugin::new(&gpu)?, GlyphUiPlugin))
        .add_glyph_material("scales", Scales { size: 0.3 })
        .add_systems(Startup, spawn_hero)
        .add_systems(FixedUpdate, walk)
        .run())
}

fn spawn_hero(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        Hero,
        Health(10),
        GlyphModel(assets.load("hero.blend")),
        GridRole::Actor,
        Transform::from_xyz(0.0, 0.0, 1.0),
    ));
}
```

`Health` is the point of the move: game data sits on the thing it describes.

## Decisions

1. **Leave out Bevy's own drawing.** Turn default features off, and do not enable
   `bevy_pbr`, `bevy_sprite_render` or `bevy_ui_render`.
2. **Keep our pipelines and shader assembly.** They use `wgpu` directly, through the
   device Bevy made. Both sides are on `wgpu` 30. Bevy's `PipelineCache` and shader
   imports would mean rewriting `shader_modules.rs` for no gain.
3. **One system draws the frame**, in Bevy's `RenderGraph` schedule. Our passes have a
   fixed order, so splitting them into many systems buys nothing.
4. **Flatten during extraction.** `FrameScene` is already the flat form of a frame. Build
   it straight from queries on the main world, with no copy of each entity in the render
   world. This keeps the cost per frame low.
5. **Keep z up, in metres.** Bevy's `Transform` does not care. Gravity is set to -z.
   Blender exports with `export_yup=False`, so models arrive z-up and nothing converts
   them. A `.glb` from elsewhere needs a turned root. Avoid `looking_at` and `forward`,
   which take -z as forward.
6. **Use Bevy's glTF loader and animation.** They bring hot reload, loading in the
   background, blending between clips and custom properties (`GltfExtras`). Two things
   of ours stay: the step that has Blender export a `.blend`, and the copying of meshes
   and textures into the renderer's shared buffers and texture array.
7. **Glide in the renderer.** Game logic runs in `FixedUpdate` at 60 Hz. A
   `PreviousTransform` component and `Time<Fixed>::overstep_fraction` give the place in
   between. `Transform` itself is never changed for drawing.
8. **Keep the panel API.** Systems in `Update` take `Ui` and describe the panels anew.
   That is once for every frame now, so a click shows in the frame that reads it.
9. **Take input out of Bevy's own resources.** What a panel uses is missing from
   `ButtonInput` and the scroll and motion of the mouse, so any system can read those.
   `GameCursor` is the cursor for games, because Bevy's `Window` also has it over
   panels. `Ui::input` has everything.

## Traps found in Bevy's source

- A window only gets a picture to draw into if a `Camera` targets it, and it is only
  presented if that camera's output was written. So our camera must be a real Bevy camera
  with its own `CameraRenderGraph`, and we must take the output through
  `ViewTarget::out_texture_color_attachment`, which is what marks it as written.
- Bevy uses `glam` 0.33 and the engine 0.34. Their vectors are different types. Use the
  one from `bevy::math` everywhere.
- `bevy_rapier3d` turns on `bevy_pbr` through its default debug drawing. Use
  `default-features = false, features = ["dim3"]`.
- The renderer needs `DEPTH32FLOAT_STENCIL8`, `RG11B10UFLOAT_RENDERABLE`, the adapter's
  full limits and, for the benchmark, timestamps. Ask for them in `RenderPlugin`'s
  settings and report a typed error if they are missing.
- With pipelined rendering, Bevy draws a frame while the next one updates. That helps the
  frame rate and adds a frame of delay. It gained under 0.1 ms in most runs, so it
  stays off.
- `FixedUpdate` runs before `Update`. Read input in `PreUpdate`, or it waits a frame.
- In a z-up export, y runs along a bone. In our loader z does. Turn a joint by -90
  degrees about x before hanging a torch or a sword on it.
- A hand-picked list of Bevy features needs `reflect_auto_register` and
  `gltf_animation`, or spawning a glTF scene panics and its clips are missing.

- Our `GridRole` things can be children of a level far from the origin. Add up places
  from the thing, not from `GlobalTransform`, which rounds to millimetres out there.
- Rendering tests can hang when they run side by side, in `engine` too. Run them with
  `--test-threads=1`.
- Bevy builds `ButtonInput` from presses and releases alone. What panels took has to be
  put back before `InputSystems` runs, or a held key is forgotten and its repeats look
  like new presses.
- `MessageReader<KeyboardInput>` and its like still see what panels took.
- A path in `CARGO_TARGET_DIR` counts from the current folder. Run cargo from the root of
  the repository, or all of Bevy compiles again.
- Bevy puts only the name of a glTF material on what it spawns. Its colour and texture
  are in `GltfMesh`, which `MaterialsOfMeshes` keeps.
- `bevy_rapier` writes the place of every `RigidBody` back into its `Transform`, fixed
  ones too. Under a parent far out that rounds it. So a solid `Body` is a `Collider`
  without a `RigidBody`.
- `bevy_rapier` walks characters at the start of a step, with what the game asked for one
  update before. `glyphs_physics` runs the same system in `FixedPostUpdate` too, so they
  walk in the update that steers them.
- The character controller adds its movement to the local `Transform`. Characters may be
  children of a level that is moved, but not of one that is turned or scaled.
- Rays find a new body only after the next step. The old engine found it at once.
- Bevy animates in `PostUpdate`. A zone on a joint is where the last frame drew the joint,
  one update behind the clip.
- `bevy_rapier` steps at most 1/60 of a second by default, so it lags behind a slower
  `FixedUpdate`. `glyphs_physics` sets `TimestepMode` to the real rate.
- Building one crate with `-p` can pick other features than `--workspace`, and then Bevy
  compiles again. Keep to one way for each target folder.

## Phases

Each phase ends with something that runs. Work happens on a `bevy` branch. The old engine
stays in the workspace until phase 5, to compare against.

### 0. Baseline

- [ ] Run the tests on `ui` and merge it.
- [x] Save the results of `game benchmark --size 2560x1440` and
      `--example stress -- 2000000`.
- [x] Save snapshots of the courtyard, pond, dungeon, sheet and a panel with a portrait.

### 1. Prototype: does it hold up?

Throwaway code. Put the old `World` and `Renderer` into a Bevy app nearly unchanged: Bevy
owns the window, device and loop, and our one system draws. Then add 10,000 entities
that move in `FixedUpdate` and are read in extraction.

- [x] The demo scene shows in a Bevy window.
- [x] Resizing and minimising work.
- [x] Benchmark it at 2560x1440, with and without pipelined rendering.
- [x] Load the hero with `bevy_gltf`, exported z-up, and check its size, pose and clips.
- [x] Write one small feature as Bevy systems, to see how it feels.

**Go on only if** all of these hold:

- The picture matches the baseline snapshots.
- Panning does not shimmer.
- GPU time is within 5% of the baseline.
- The whole frame stays under 4.2 ms, if the baseline does.

**Otherwise** stay on the engine, and put `bevy_ecs` and `kira` into it instead.

Results at 2560x1440, with 38,860 glyphs:

| | Frame | GPU |
| --- | --- | --- |
| Engine alone | 2.20 ms | 1.77 ms |
| Bevy | 2.5 ms | 1.78 ms |
| Bevy with 10,000 moving entities | 2.5 to 2.7 ms | 1.78 ms |

The 10,000 entities are read and flattened, but not drawn. All five pictures match the
baseline, and panning does not shimmer. The hero from `bevy_gltf` has the same size, clips
and skinning as from our loader. Resizing and minimising were checked in a window of the
`glyphs` crate.

### 2. Renderer plugin

- [x] Create `glyphs`. Move `render`, `glyph` and `material` into it.
- [x] Settle the components: `GlyphModel`, `GridRole`, `GlyphCamera`,
      lights and mirrors.
- [x] Register materials on the `App`, with the same derive and WGSL hooks.
- [x] Load models with `bevy_gltf`. Materials are matched by their Blender name.
- [x] Wrap the Blender export in a small `AssetLoader` for `.blend` files.
- [x] Read joints from Bevy's skinned meshes, and measure 100 animated characters.
- [x] Build `FrameScene` from queries. Models first, then rigs, lights and mirrors.
- [x] Port swarms, bursts, fields and wind. Each pass takes its data, not a `World`.
- [x] Port `Offscreen`, then `engine/tests/rendering.rs` along with each feature.

**Done when** every rendering test that needs no panel passes, and the numbers still meet
phase 1's limits.

Results at 2560x1440:

| | Frame | CPU | GPU |
| --- | --- | --- | --- |
| 2,000,000 glyphs, old engine | 5.1 ms | | 4.9 ms |
| 2,000,000 glyphs, `glyphs` | 5.6 ms | | 5.1 ms |
| 100 walking knights | 3.3 ms | 2.8 ms | 1.0 ms |
| 400 walking knights | 10.1 ms | 8.8 ms | 2.5 ms |

The knights cost mostly CPU time, in Bevy's animation and in our reading of the joints.
The demo scene is measured again in phase 5, when it runs on `glyphs`.

### 3. Panels

- [x] Create `glyphs_ui` with layout, widgets, painting and themes as they are.
- [x] Feed it Bevy's mouse and keyboard input. Input meant for a panel must still not
      reach the game.
- [x] Port portraits. They name an `Entity` instead of an `ObjectId`.

**Done when** the UI tests and the panel rendering tests pass.

`glyphs_ui/examples/panels.rs` shows every kind of panel. `ShownView` in `glyphs` has the
view of the frame that is about to be drawn, for labels over things in the world. Its
character grid is pinned in the main world, no longer in the renderer.

### 4. Physics

- [x] Add `bevy_rapier3d`, stepping in `FixedPreUpdate`, before game logic.
- [x] Move characters to its `KinematicCharacterController`. Keep our rules for gravity,
      steps and jumps.
- [x] Port water, zones and joints as plugins of their own.

**Done when** the tests in `scene/physics/tests` pass with the same numbers. If the
controller cannot match them, keep `scene/physics` and run it as a plugin. It already
uses the same Rapier version, 0.36.1.

The controller matches them, so `glyphs_physics` uses it. Its settings change with each
step: in the air it neither climbs steps nor snaps to the ground. Physics
steps in `FixedPreUpdate`, so game logic in `FixedUpdate` runs after it without an order
of its own.

Water and zones are entities, so they move with the level or joint that they are children
of. `Joints` in `glyphs` finds a joint by its bone's name. How long a clip has played is
Bevy's to tell now, and its count stops at the end of the clip.

`glyphs_physics/examples/yard.rs` shows all of it.

### 5. The demo, then the switch

- [x] Split `Demo` into plugins: hero, animals, pond, weather, journey.
- [x] Make a level a root entity whose children go with it. `LevelMemory` becomes
      components that are saved and put back.
- [x] Port `snapshot`, `benchmark` and their options.
- [x] Compare every snapshot with the baseline.
- [ ] Delete `engine`. Update `DESIGN.md`, `GUIDE.md`, `LEVELS.md` and `CLAUDE.md`.

The demo lives in `demo` until `engine` and the old `game` go. `GlyphLevel` draws a file
as a level and triggers `LevelReady`, where the game adds the rest. `Markers` finds its
empties, `Faces` spreads roots over a material, and `GlyphSwarm` removes a swarm with its
entity. `LevelMemory` sits beside the level and keeps the places of `Remembered` things.

The old tests of the demo pass with the same numbers. Known differences in the snapshots:

- Some crates and barrels land up to 70 cm from where they did. Nobody has confirmed why.
- Some characters on dirt and stone differ. Nobody has looked into why.
- The pond is about 3 pixels off, probably because the hero walks one update less.

`benchmark --size 2560x1440` in a release build, measured three times in turn:

| | Frame | CPU | GPU |
| --- | --- | --- | --- |
| Old game | 2.22 ms | 0.57 ms | 1.77 ms |
| Demo on Bevy | 2.87 ms | 1.71 ms | 1.76 ms |

`Level::ground_at` is not ported, because the demo does not use it.

**Trap**: Rapier copies a thing's `Velocity` into its body before each step, so whatever
changes the body in between has to update `Velocity` too. `note_shoves` does that for
characters.

### 6. The game

New work, no longer part of the move:

- **Audio**: start with Bevy's own. Change to `bevy_kira_audio` if music needs fades or
  layers.
- **Game flow**: Bevy `States` for menu, playing, dialogue and paused.
- **NPCs**: components for needs, goals and schedules, with small systems over them. Add
  a behaviour plugin only when plain systems get messy.
- **Story**: `bevy_yarnspinner` for dialogue, shown in our panels. Story flags are one
  resource, which is also what gets saved.

## Risks

| Risk | Answer |
| --- | --- |
| Frame time grows | Phase 1 measures it before anything is ported |
| Glyphs shimmer again | The rendering tests move along with each feature |
| Bevy releases break the renderer | Pin the version. Upgrade on purpose, between milestones, once the plugins we use support it |
| Builds get slow | Few Bevy features, and `dynamic_linking` while developing if it works on Windows here |
| The move never ends | No new engine features until phase 5 is done |
