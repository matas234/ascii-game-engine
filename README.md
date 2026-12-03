# Game Engine

A text-first game engine in Rust. Everything on screen is made of glyphs:
characters drawn on the GPU with their own colour, glow, scale and rotation,
placed freely instead of on a grid.

Games are 3D models seen through a fixed, tilted camera. Each model is drawn
as glyphs fixed to its surface, about one character apart, that face the camera
and turn with the model. 2D glyph art, made with the converter and the editor,
is for UI, text and hand-drawn details. Features get added when a game needs
them.

## Layout

- `engine/`: the library. Window, renderer, text, input and timing, and in
  `engine::world` the 3D parts: models, materials, the grid, cloth and water.
- `game/`: demos built on `engine`.
- `converter/`: a command-line program that turns images into glyph art.
- `editor/`: a separate native program for editing glyph art, built with
  `egui`. It uses the engine's built-in features only, not a game's own code.

## Requirements

- Rust stable, installed with rustup.
- Windows: the MSVC toolchain with the "Desktop development with C++" build
  tools. The GNU toolchain fails to build the dependencies on this machine
  because `dlltool` is not on PATH. Either prefix every command with
  `cargo +stable-x86_64-pc-windows-msvc`, or make MSVC the default once with
  `rustup default stable-x86_64-pc-windows-msvc`. The commands below assume
  the default.

## Run

```sh
cargo run -p game
```

This shows the first milestone scene: text at 64, 24 and 12 px, glowing
glyphs, and a two-frame robot loaded from `game/assets/robot.json`. The arrow
keys or WASD move the robot. A `+` follows the mouse and glows while the left
button is held.

Other modes:

```sh
cargo run -p game -- --sphere   # a turning sphere made of surface glyphs
cargo run -p game -- --fox      # the Fox sample model, the same way
cargo run -p game -- --materials  # fur, scales and grass in the wind
cargo run -p game -- --walk     # the Fox walking through grass; Shift runs
cargo run -p game -- --cloth    # the same, with a cape and a flag in the wind
cargo run -p game -- --water    # the same, wading through a pond in the rain
cargo run -p game -- --showcase # all of it: cape, flag, pond, scaled egg, grass
cargo run -p game -- --meadow   # the showcase as a level made in Blender
cargo run -p game -- --snapshot frame.png   # render one frame to a PNG, no window
cargo run --release -p game -- --stress 30000     # 30,000 rotating glyphs
cargo run --release -p game -- --benchmark 30000  # same, offscreen, average time
cargo run --release -p game -- --walk --frame-time  # a scene's frame, offscreen
```

`--stress` prints the frame time every second. Use `--release` for both
performance modes; debug builds are several times slower.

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

| Field | Required | Meaning |
|---|---|---|
| `id` | yes | Stays the same for the same glyph in every frame |
| `char` | yes | One Unicode character. Characters the font lacks draw as `?` |
| `pos` | yes | `[x, y, z]` relative to the pivot |
| `colour` | yes | `#rrggbb` or `#rrggbbaa`, sRGB |
| `scale` | no | Default 1 |
| `rotation` | no | Degrees, counter-clockwise. Default 0 |
| `glow` | no | Glow strength. Default 0 |
| `glow_colour` | no | Default: the glyph's colour |
| `background` | no | Fills the character's box. Default: none |

Unknown fields are rejected, so a typo fails loudly instead of being ignored.

Coordinates:

- 1 unit is one character tall. The camera decides how many pixels that is, so
  art looks the same at any resolution.
- In 2D art, y points up the screen. The image converter flips images once
  on import. In the 3D world, x is east, y is north and z is up, and a camera
  at pitch 0 looks straight down, so 2D art is the world seen from above.
- Each asset has a pivot. Glyph positions are relative to it, so an NPC with
  its pivot at its feet stands on the ground where it is placed.
- In 2D, z is the drawing layer. Within a frame, list glyphs from the lowest
  layer up. The renderer draws them in file order and keeps a depth buffer,
  so a glyph listed after a higher one would be hidden behind that glyph's
  soft edges. Loading rejects a frame whose z goes down.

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

JSON is the format for now. A compiled binary format can follow if load times
or file sizes call for it.

## Levels

A level is a glTF file exported from Blender. `engine::world::level` loads
every object where it was placed, each group of faces with its material, and
every empty as a marker.

- **Scale**: 1 Blender metre is 8 characters tall. A custom property
  `characters_per_metre` on the scene changes it.
- **Materials by name**: select faces and give them a material. Its name says
  how the engine draws them, such as `turf` or `water`; Blender's own shading
  is ignored except for Base Color. Blender's `.001` on copied materials is
  dropped. Faces without a material are a load error.
- **Custom properties** on a material set its kind and settings, such as
  `kind = scales` and `rim = #4dd9bf`. On an empty they are for the game, such
  as `spawn = flag`.
- **Kinds**: a material's kind is its `kind` property, or else its name.
  Built in are `turf` (grid tufts, with blades near actors and in gusts),
  `dirt` and `courses` on the grid, and `shaded`, `fur`, `scales`, `fabric`
  and `grass` as free glyphs. A game adds its own with `Kinds::add_free`,
  `add_grid` or `add`. The other properties are the kind's fields; a name it
  does not have is a load error. Colours are `#rrggbb` or three linear
  numbers. `spacing` sets how far apart free glyphs are.
- **Water**: faces called `water` (or `kind = water`) must be flat. They fill
  with water at their height, which ripples where actors wade and, with
  `raindrops_per_second`, in the rain. A behaviour like this draws its own
  surface in place of the faces; a game adds its own as part of a kind's
  look.
- **Export**: glTF Binary, with Include > Custom Properties ticked. Without
  it the properties are dropped.

`game/assets/levels/meadow.py` builds the demo's level in Blender:

```sh
blender --background --factory-startup --python game/assets/levels/meadow.py
```

## Converting images

```sh
cargo run --release -p converter -- in.png out.json --preview preview.png
```

| Option | Meaning |
|---|---|
| `--columns N` | Width in characters. Default: image width / 4, at most 320 |
| `--characters TEXT` | Characters to choose from. Default: printable ASCII |
| `--brighten AMOUNT` | 0 to 1, see below. Default: 0 |
| `--glow AMOUNT` | Glow strength of the brightest cells, 0 for none. Default: 0.6 |
| `--match METHOD` | `density` or `shape`, see below. Default: `density` |
| `--detail N` | Add up to N glyphs off the grid, see below. Default: 0 |
| `--edges N` | Add up to N line characters along edges, see below. Default: 0 |
| `--preview PATH` | Also render the art to a PNG |

The converter writes the base layer: one glyph per cell of a grid shaped like
the font's character box, at z = 0. For each cell it:

- averages the colour of the cell's visible pixels, in linear light, and the
  alpha of all its pixels,
- picks the character whose ink covers the share of the character box closest
  to how bright the cell is. Coverage is measured from the font atlas, so the
  ranking matches what the engine draws. Brightness is the cell's strongest
  colour channel, so saturated colours such as pure blue get dense
  characters too,
- gives the glyph the average colour and alpha, so half-transparent areas
  draw as translucent glyphs,
- makes cells above 60% brightness glow, more the brighter they are.

A dark cell gets a sparse character in a dark colour, so it is dimmed twice:
a brown cell at 20% draws at about 20% of 20%. That gives strong contrast,
with dark areas fading out and bright ones standing forward. `--brighten`
trades that contrast for detail in the dark areas. At 1 every glyph is drawn
at full brightness and only the character shows how dark a cell is, so a cell
at 20% draws at 20%. Values in between keep part of the darkness.

Glow above about 1 turns large bright areas into white blobs, because the
bloom of neighbouring glyphs adds up.

Cells that are almost fully transparent, or match a space, get no glyph. Ids
count from 1, row by row from the top left. The pivot is the bottom centre of
the image, so a character drawn at the ground's y stands on it. The engine
call is `engine::convert_image`, so the editor can use it too.

`--characters " ░▒▓█"` gives smooth block shading. The engine draws light ink
on a dark background, so a dark subject on a bright background comes out as
sparse characters.

`--match shape` picks characters by shape as well as ink, so edges become
`/`, `|`, `_` or `L` instead of shading. The converter splits each cell and
each character's ink into an 8 x 18 grid and picks the character with the
highest SSIM score. Both grids are blurred slightly first, so a line that
misses a character's stroke by a little still matches it. The score leaves
out SSIM's contrast term: ink is scaled up so the densest character matches a
white cell, which gives thin characters more contrast than any cell has.
Flat cells still get characters of the right density.

Characters sit on the font's baseline, so a line along the very bottom of a
cell matches nothing well: `_` is drawn above the descenders.

A release build converts a 120-column image in about 1.8 s with density
matching, most of it building the font atlas, and 5 s with shape matching.

### Detail

`--detail N` adds up to N glyphs at free positions, on z = 2, over the base
layer and edges. The converter draws the base layer on a
canvas at the image's resolution and compares it with the image, styled the
way the base draws it. Then it repeats:

- find the half-cell area that differs most from the image,
- try every character there, nudged up to 2 px each way, with the colour that
  fits best,
- keep the best one if it cuts the difference enough.

It compares squares about a sixth of a cell tall, roughly a stroke and the
gap beside it, so the gaps inside a glyph do not count as missing detail.
Comparing single pixels stacked glyphs up to fill those gaps and painted over
the image. Detail glyphs are never darker than what they cover: over a game
scene a darkening glyph would show as black ink. The converter stops early
when no spot improves enough.

On a 1137 x 1891 image at the default 284 columns (45,802 base glyphs),
release build:

| `--detail` | Time |
|---|---|
| 0 | 3.9 s |
| 3,000 | 6.0 s |
| 10,000 | 11.4 s |

At 120 columns the same image took 51 s for 10,000 detail glyphs, and the
search stopped at 8,115 because few spots still helped. With small cells
the base layer already draws most of the image, so detail sharpens rings,
lines and sparks without smearing.

Glow from bright base cells shines through detail glyphs, so very bright
areas show bands.

### Edges

`--edges N` adds up to N line characters on z = 1, between the base layer and
detail. The converter finds edges with a Sobel gradient on all colour
channels, thinned to one pixel, and walks them strongest first. On each edge
it tries the line characters closest to the edge's direction, with the
stroke's centre on the edge, and keeps the one that cuts the difference from
the image most, if it cuts it enough. Edge pixels near a placed stroke are
skipped, so glyphs follow an edge one stroke length apart. Detail is placed
after edges, on the same canvas.

A line character is one whose ink is at least 3 times longer than wide and
straight: `| / \ - _ ! [ ] : ;` and similar. Braces and parentheses are long
but bent, so they are left out.

On the same 1137 x 1891 image at 284 columns, release build, no preview:

| `--edges` | Time |
|---|---|
| 0 | 1.8 s |
| 3,000 | 2.1 s |
| 10,000 | 2.1 s |

At 10,000 the converter stopped at 8,007 edges because no other edge helped.

## Editor

```sh
cargo run --release -p editor -- art.json   # the file is optional
```

The canvas is the engine's own render, glow included, so art looks as it
will in a game. Right or middle drag pans and the scroll wheel zooms.

- **Select (V)**: click a glyph, or drag a box around glyphs, to select them.
  Shift adds to the selection, Ctrl+A selects the whole frame and Esc clears
  it. Dragging a selected glyph moves the selection by whole cells, or freely
  with Alt held. One selected glyph shows its character, colour and glow to
  edit. H flips the selection left to right and Delete removes it. The
  selection is a set of glyph ids, so it follows the same glyphs across
  frames.
- **Copy and paste**: Ctrl+C puts the selection on the system clipboard as a
  one-frame asset in the JSON format, so art can move between editor windows.
  Ctrl+V pastes it into the cell under the pointer with new ids, and Ctrl+X
  cuts.
- **Text (T)**: click a cell and type. Characters land on the grid in the
  brush's colour and layer, a space clears a cell, Backspace steps back and
  clears, Enter starts the next line and Esc stops. Everything typed after one
  click undoes in one step, and keys typed into text are not shortcuts.
- **Pivot (P)**: click where the asset's pivot goes, such as a character's
  feet. It snaps to half cells, and every frame moves so that point becomes
  the origin. An orange cross always marks the pivot.
- **Flip asset** mirrors every frame around the pivot, so a character faces
  the other way. Flipping swaps mirrored characters such as `/` and `\`, `(`
  and `)`, and box-drawing corners. Letters stay as they are.
- **Brush (B)**: drag to apply it within its radius. Paint changes the
  character and colour of glyphs under it, Draw fills grid cells on one layer
  and adds glyphs where cells are empty, and Erase removes glyphs. New glyphs
  line up with the frame's first glyph, so they fit converted art.
- **Frames**: duplicate, delete and reorder frames and set their duration.
  Space plays the animation, and the left and right arrows step through it.
  A duplicated frame keeps its glyph ids.
- Ctrl+Z and Ctrl+Y undo and redo, up to 50 steps. One stroke is one step.
  Ctrl+S saves and Ctrl+O opens.

Changing a glyph's colour also sets its glow colour. The editor checks the
same rules as the loader when it saves.

The engine renders into a texture through `TextureRenderer`, which the editor
shows as an image. egui treats texture colours as already gamma-encoded, so
it samples `encoded_view`, which reads the sRGB bytes without decoding them.
Sampling the sRGB view showed every colour too dark.

`cargo test -p editor` drives the real UI headlessly with `egui_kittest`. Set
`EDITOR_SNAPSHOT` to a folder to save what those tests draw as PNGs.

On the 1137 x 1891 portrait converted with 10,000 edges (53,809 glyphs), in
that test harness, which also runs accessibility checks each frame:

| Build | Open | Frame |
|---|---|---|
| Release | 2.3 s | 17 ms |
| Debug | 5.9 s | 33 ms |

## Rendering

- Glyphs are MSDF (multi-channel signed distance fields), so they stay sharp
  at any size. Outlines come from `ttf-parser`, and `fdsm` generates the
  distance fields at startup from the bundled JetBrains Mono
  (`engine/assets/fonts`, SIL Open Font License).
- The atlas also stores the true distance. The shader uses the MSDF only near
  a glyph's edge and the true distance elsewhere. Without that, stray lines
  appear around glyphs at small sizes.
- The font must cover printable ASCII, box-drawing (`─│┌┐`), block elements
  (`░▒▓█▀▄`) and symbols such as `≈ · •`.
- The renderer draws a flat list of glyph instances and does not care where
  they came from. Occluder triangles hide the glyphs behind them and are
  never drawn.
- A camera matrix positions everything. The camera is orthographic, and
  `Camera::pitch` tilts it from looking straight down. At pitch 0 it is the
  2D view. Glyph quads lie along the screen's axes, so they face the camera at
  any pitch.
- A depth buffer handles layering.
- Glyphs use premultiplied alpha and are not sorted. Sorting is added only if
  overlaps visibly break.
- Glow is one bloom pass over the whole frame, not a halo per glyph, so its
  cost does not grow with the glyph count.

## Plan

1. Glyph renderer: MSDF atlas, instanced glyphs, camera matrix, depth buffer.
   Done.
2. Bloom glow pass. Done.
3. Fixed timestep and keyboard and mouse input. Done.
4. JSON asset format, loading and flipbook playback. Done.
5. Image-to-glyph converter: the base layer, matched by ink coverage. Done.
6. Shape matching: compare each cell with every character's ink with SSIM, so
   edges become `/`, `|` or `_` instead of density shading. `--match shape`.
   Done.
7. Detail layers: free glyphs on z = 2 placed off the grid where the drawn
   result differs most from the image. `--detail N`, default 0. Done.
8. Edge layer on z = 1: find edges in the image (gradient on every colour
   channel, thinned to one pixel), then propose a line character for each
   edge, strongest first, spaced one stroke length apart. A proposal is kept
   only if it improves the canvas, as detail glyphs are, so edges the base
   already draws, and thin lines found as two edges, add nothing. Glyphs are
   not rotated. Each character's stroke angle, centre and length are measured
   from the font: `/` and `\` lean about 65 to 70 degrees, `-` sits at
   mid-height and `_` on the baseline. `--edges N` is a budget, default 0.
   Done.
9. Editor: edit characters and colours one glyph at a time, paint, draw and
   erase with a brush, and edit animation frames. Done.
10. Asset tools in the editor: select glyphs with a box, then move, copy, cut
    and paste them; a text tool that types onto the grid; flip a selection or
    the whole asset, swapping mirrored characters such as `/` and `\`; set
    the asset's pivot. Done.
11. Tilted camera and surface glyphs: `Camera::pitch`, glyphs that face the
    camera, and a turning sphere of glyphs fixed to its surface (`--sphere`).
    Done.
12. glTF models: load a model's first mesh, scatter points evenly over its
    surface, hide points that other parts cover with a depth map, and shade
    them by a sun (`--fox`). Done.
13. Materials: rules that pick each point's character and colour from its
    place on the surface, its light, its direction and time. `Shaded` picks
    density by light, `Fur` draws strokes along a combing direction, `Scales`
    draws overlapping rims in offset rows of uv, and `Grass` leans blades in
    waves of wind (`--materials`). Done.
14. Animated models: glTF skins and animations. Each surface point remembers
    its triangle and its weights there, so it follows the triangle as the
    skeleton poses the mesh (`--walk`, hold Shift to run). Done.
15. Cloth: a Verlet sheet of particles held by links, pinned to points that
    move, pushed by wind and kept off surfaces. Its triangles stay the same
    from frame to frame, so its surface points ride on it as they do on a
    skinned model. The Fox wears a cape and circles a flag (`--cloth`). Done.
16. Water: a round pond whose surface moves by the wave equation over a grid
    of heights, still at the shore. Legs below the surface push it down and
    raindrops land on it. `Ripples` draws flat water as `-`, sloping water as
    `~` and `≈`, crests as foam and the sun's reflection as a glint. The
    water's triangles hide the legs and grass under it (`--water`). Done.
17. Grid materials: still surfaces (ground, paths, buildings) are drawn on a
    grid of character cells fixed to the world, so the camera can follow the
    fox while the grid stays put. A paint colours each surface into a fine
    image on that grid, and the image converter draws it with its base,
    edge and detail passes. Moving things stay free glyphs and clear the
    cells they cover. Grass is turf on the grid, with free blades only where
    the fox pushes them aside or a gust passes. The showcase adds a stone hut
    with a tiled roof and a dirt path. Done.
18. 3D in the engine: the surface, material, grid, model, cloth and water
    code moves from `game` into `engine::world`. Demo content (the pond, the
    cape and flag, the demos) stays in `game`. Done.
19. Materials made once: a material gets everything that changes each frame
    from its sample (the object's turn, the character width, the actors the
    game lists), so a material is a plain value built once. Done.
20. Only what is on screen: each frame builds the depth map over the visible
    rectangle and skips grid glyphs and objects outside it, so a frame costs
    the same in a small level and a large one. Done.
21. Levels from Blender: a level is a glTF file. Every object keeps its
    place, turn and scale; 1 Blender metre is 8 characters. Each face's
    material name picks how it is drawn. Empties with custom properties are
    markers the game reads, such as where the player starts. Done.
22. Material kinds: a game registers kinds by name, such as `scales` or
    `beach`, each a Rust type read from the material's custom properties in
    Blender. A surface can have a grid paint, free glyphs on scattered
    points, and a behaviour, in any mix. Unknown names and misspelt
    properties are load errors that name the object and material. Done.
23. Behaviours: water fills any patch of faces named for it, with its shore
    at the patch's edge. Done.
24. Walking: the height of the ground under a point, from the level's
    surfaces, so the player walks over hills and up ramps. Done.
25. The walk demo as a level built in Blender, with the timings of a level
    of its size written down here. Done.
26. Hiding on the GPU: a scene holds occluder triangles, the still ones
    uploaded once and the moving ones each frame. A depth-only pass draws
    them, and the glyph shader drops a glyph whole when an occluder is
    nearer than its anchor. The CPU depth map goes. Done.

The first milestone loads a hand-written file of about 50 glyphs, each with
its own position, scale, rotation, colour and glow, and plays a 2-frame
flipbook. It is done when:

- the glyphs read clearly at 12 px and at 64 px,
- the frame time with 30,000 glyphs on screen is measured and written down,
- clippy and the tests pass.

All three are met. Frame time, measured offscreen at 1280x720 with
`--benchmark`: rotating glyphs, one in ten glowing, waiting for the GPU every
frame. RTX 2070 Super, Ryzen 7 3700X.

| Glyphs | Release | Debug |
|---|---|---|
| 1,000 | 0.5 ms | |
| 30,000 | 2.0 ms | 12.5 ms |
| 100,000 | 5.6 ms | |

Converting the walk scene's backdrop at the first frame (10,044 cells, an
image of 1116x540 pixels, release build):

| Passes | Time |
|---|---|
| Base only | 1.8 s |
| Base, one edge per 6 cells, one detail per 10 | 9.2 s |
| Base, one edge per 25 cells, one detail per 40 | 2.2 s |

The game uses one edge per 25 cells and one detail per 80. The edge and
detail passes are most of the cost; a larger world would need the backdrop
converted in chunks, or saved once as an asset.

Frame time of the walk demo, measured offscreen at 1280x720 with
`--frame-time` (update, draw and render, release build). The larger field is
twice as wide and deep, four times the area:

| Scene | Whole world | Only what is on screen |
|---|---|---|
| `--walk` | 8.0 ms | 5.3 ms |
| `--showcase` | 9.9 ms | 7.2 ms |
| `--walk`, field 4x | 27.6 ms | 6.2 ms |
| `--showcase`, field 4x | 29.5 ms | 8.2 ms |

The same scene as a level from Blender, `--meadow`, took 10.7 ms. Its ground
is 56,000 small triangles, so the path's edge follows the faces, and those on
screen go into the depth map every frame. A coarser ground with the path as
its own object would cost less.

Drawing the whole world, the depth map covered every surface and every grid
glyph was filtered and sorted each frame. Now the depth map covers the
screen, and grid glyphs and grass are kept in squares so a frame looks only
at the squares on screen.

Building that depth map on the CPU took 6 of the meadow's 10.4 ms, and
gathering its triangles another 1.2 ms. With occluders hidden on the GPU
(step 26), the same frames take:

| Scene | CPU depth map | GPU occluders |
|---|---|---|
| `--walk` | 5.2 ms | 2.2 ms |
| `--showcase` | 7.1 ms | 3.2 ms |
| `--meadow` | 10.4 ms | 3.2 ms |

Of the meadow's 3.2 ms, about 1.6 ms is the CPU: free glyphs and the
pond 0.5 ms, sorting 3,800 glyphs 0.35 ms, occluders and the fox's pose
0.3 ms, update 0.25 ms and grid glyphs 0.2 ms. The rest is the GPU and
waiting for it. The GPU draws every still occluder each frame, on screen or
not: 46,000 triangles for the meadow.

The debug build is slower because the engine's own code is not optimised.
Dependencies are, through `[profile.dev.package."*"]`.

## Later

These wait until a game needs them.

- **Point density by distance**: with a perspective camera, points fade in by
  priority as the camera gets closer, so glyphs do not slide across surfaces.
  The fixed orthographic camera does not need it.
- **Behaviours on the GPU**: behaviours and materials run on the CPU. One can
  move to the GPU inside the engine without changing levels.
- **Chunked grids**: the grid is converted whole when a level loads. A large
  level would convert it in chunks with overlapping margins, or save it next
  to the level file.
- **Named animations** for 2D assets: several, such as idle and walk, in
  format version 2, with onion skinning and in-betweens.
- **2D scenes**: a scene file that places 2D asset instances.
- **Converter layers**: add an image as another layer of an existing asset,
  with its own z and offset.
- **Converter input**: JPEG, and animated GIF frames as flipbook frames.
- **Effect cycles** in the editor: flicker, pulse, sway and drift loops
  generated on a selection. Until then they are animated by hand.
- **Cutout rigs**: groups of glyphs that move and rotate as one part around
  their own pivot.
- **Distance**: 2D has none, so assets drawn smaller are scaled. Lower-density
  versions of an asset, and fading far layers, come with 3D.
- **Web**: the engine can be ported to WebGPU. It is not needed while the
  editor is native.

## Timing and input

`Game::update` runs at a fixed rate, 60 times a second by default
(`Settings::updates_per_second`), whatever the frame rate. A frame may run no
updates or several. After a stall longer than 250 ms the game slows down
instead of catching up. `draw` runs once per frame.

`update` receives an `Input`:

- `key_held`, `key_pressed`, `key_released` take a `KeyCode`. Keys are
  physical positions, so WASD stays in place on any keyboard layout.
- `mouse_held`, `mouse_pressed`, `mouse_released` take a `MouseButton`.
- `cursor_position` is in world units, through the camera of the last frame,
  and `None` outside the window.

"Pressed" and "released" last for exactly one update, so a tap between two
updates is still seen. Losing window focus releases every held key.

## Decisions

- The renderer takes glyphs and occluder triangles, and only glyphs reach
  the screen. Occluders go into a depth texture of their own. The glyph
  shader reads it at each glyph's anchor and drops the whole glyph when an
  occluder is more than 0.3 units nearer, so no glyph is cut by an edge.
  Materials still run for points that end up hidden.
- A material is a Rust trait: `glyph(&Sample) -> Option<Glyph>`. The sample
  holds the point's world position and normal, its uv, its colour, its light,
  the time and the camera's axes, so a material can draw strokes that follow
  the surface as seen on screen.
- The grid is a lattice on the screen plane, anchored to the world's origin.
  The camera only slides, at a fixed pitch, so the lattice moves with the
  world and never swims. A camera that turns or zooms would need the grid
  rebuilt.
- The backdrop is converted once, at the first frame. The converter draws
  with symbols only: letters match brick corners too well, and `$&@` read as
  noise in grass.
- Cloth is simulated on the CPU at the fixed update rate. It is kept off a
  model by the model's own surface points: a particle closer than the cloth's
  thickness to the nearest point is pushed out along that point's normal.
  Thin sheets are drawn from both sides, lit by the sun on either face.
- Skinning runs on the CPU each frame: every corner of the mesh is moved by
  its joints, then each point is placed by its triangle's corners. Cubic
  spline animations are drawn as straight lines between their keys.
- Model points are scattered once, no two closer than a set spacing, so they
  spread evenly without clumps.
- Dense effects are not capped in the engine. Measure first, then cap.

## Credits

- JetBrains Mono, SIL Open Font License.
- `game/assets/models/Fox.glb` from the Khronos glTF Sample Assets: model by
  PixelMannen (CC0), rigging and animation by tomkranis (CC BY 4.0), glTF
  conversion by @AsoboStudio and @scurest (CC BY 4.0).
