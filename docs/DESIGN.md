# Design

Bevy plugins that draw 3D worlds as text. A hidden 3D render supplies depth,
colour, light and surface data. Shaders turn that data into glyphs, and only
glyphs reach the screen, on black.

The picture should read as ASCII in a terminal first. Most of it is a strict
character grid. The glyphs that leave the grid (grass, outlines, sparks, cloth)
are what make it more than that.

## Coordinates and camera

- 1 unit is 1 metre. Right-handed, z up, as in Blender. Models face -Y.
- The camera is orthographic, turned 45 degrees and tilted 35 degrees down by
  default. `GlyphProjection::Orthographic` holds the zoom.
- The camera glides between two updates, as objects do. Drawn only where updates put
  it, the world would stand still for several frames and then jump, which looks blurred.
- Places count from a whole metre near the camera before a matrix touches them, because
  `f32` is too coarse far out. Materials still get places in the world.
- The camera and every moving object snap to whole pixels on screen. A still
  world then rasterises to the same pixels wherever the camera goes, so glyphs
  do not shimmer. This is the reason for the orthographic default.
- The picture is drawn a little larger than the screen and then cut. The margin
  keeps glyphs whose middle is just outside, and leaves room to put the world's
  origin on a multiple of 16 pixels, so half-size passes such as bloom stay still.

## How a frame is drawn

1. **Fields**: 2D simulations on the GPU (water waves, trampled grass).
2. **Shadow map** for the sun.
3. **Geometry**: the 3D scene into a G-buffer: instance id, base colour, normal,
   surface coordinates and depth. Mirrors draw the reflected scene into the same
   buffer behind a stencil, so reflections become glyphs like anything else.
   Textures are layers of one array, so drawing never rebinds them. They are read at the
   level where a texel is about half a glyph wide.
4. **Anchors**: a compute pass finds the pixels where a glyph belongs.
5. **Glyphs**: one compute pass per material kind turns anchors into glyphs. Light
   is worked out here, per glyph and not per pixel, which is what makes it cheap.
   Outlines, swarms and bursts add their own glyphs to the same buffer.
6. **Halo**: a copy of the depth, brought forward around things that stand in front
   of others.
7. **Text**: all glyphs in two indirect draws, tested against that depth, each cut to
   the box of its ink. Then the panels over them, from the lowest up, and bloom.

No step reads back to the CPU, and CPU cost does not depend on the glyph count.

## Where glyphs go

Characters follow shape too: `line_character` picks `/ \ | - _` along a joint or a
plank, so lines on a surface read as lines while staying on the grid.

Every material has a `Look`: a cell size, a layout and an outline.

- `Layout::Grid`: upright rows and columns, pinned to the object's origin on
  screen. Still scenery shares one grid. It is pinned to the world while the camera
  pans, and to the point the camera looks at while it turns or zooms, so it never races
  across the screen. This is the bulk of a picture.
- `Layout::Surface`: a lattice in the surface's own uv, so glyphs ride on it as it
  bends and turns. Where the surface shrinks on screen, every second glyph
  fades out, so the spacing stays even and nothing pops.
- **Outlines** sit on silhouettes and creases. They keep to the object's rows but
  slide freely along them, so a contour is exact.
- **Swarms** are free points: blades of grass, fireflies, rain. Each is placed by a
  WGSL function of its root, its seed and the time.
- **Bursts** are free points too, set off by the game. The CPU sends one record for each
  burst, and the graphics card works out every particle from its number and its age.

Materials pick from four glyph sizes, so a hero can be drawn finer than the floor.
The zoom never changes a glyph's size. Zoomed out, things are made of fewer glyphs, so a
game has to stop the zoom while its smallest important shape still reads. The demo stops
at 48 pixels to a metre, where the hero is still a figure.

A glyph's `scale` takes 4 spare bits, in steps of a quarter of a doubling. The atlas
holds letters at four times their size, so they stay sharp when they grow. Only glyphs
at their usual size sit on whole pixels, so scaling is for things that move.

A glyph is cut where something nearer covers it, with a thin dark gap around it.
Glyphs blend by taking the brighter one, so their order does not matter and cannot
flicker. Solid glyphs, such as blades of grass, also hide what is behind their ink. They
are drawn twice: first into that depth alone, then with all others as usual.

## Materials

A material is a Rust struct with the settings and a WGSL file with up to three
functions: `displace` (per vertex), `paint` (per pixel) and `glyph` (per glyph).
The settings derive generates the matching WGSL struct.
In WGSL, `'#'` is a character and `" .:-=+*#"` a ramp of them.

## Panels

A panel is a small terminal: a canvas of cells in one letter size, with one character to
a cell. Overlapping text cannot be expressed, and lines that meet become one character,
such as `├`. Panels stand on one grid, so their frames line up. Only a panel that is
being dragged leaves it: it follows the cursor by pixels in every frame, and settles on
the nearest cell when it is let go.

Systems describe every panel anew in each frame, through `Ui`. The widgets are then laid
out, widths before heights because text wraps, so sizes may depend on what comes later.
Answers to "was this clicked" come from the places of the last frame, which is also what
the player saw. The glyphs go to the graphics card only when one changes, and then all
of them do. A panel that is dragged or stands above a point in the world changes
whenever it moves.

Backdrops only take light away from what is below, so nothing but glyphs reaches the
screen. Panels are drawn from the lowest up, each with its backdrop, its portraits and
its characters.

A portrait is not a second renderer. Its panel hides that part of the world anyway, so
the hidden render is emptied there and the object drawn in its place, moved so that the
world's camera sees it as the portrait wants. Every pass then treats it like the world.
Its glyphs go to the end of the glyph buffer, because they are drawn later, with their
panel. Shaders see its positions and normals in the portrait's own axes, so it looks the
same wherever the world's camera is.

## Wind and water

The `Wind` resource drives one field of gusts that `wind_at` reads anywhere, so grass
and cloth sway together. Gusts travel with the wind. How far they have come is added up
over time, so they do not jump when the wind changes.

Grass is a swarm with one stroke for each blade, over islands of letters that keep to
the grid. A field treats the blades as springs: they bend in a gust and swing on after
it. Strokes keep their size when the camera comes closer, so more of them grow in. A
blade whose root lies under something thin, such as the path, is left out.

Fields are 256 x 256 cells over an area of ground, stepped on the GPU. The ripples
follow the wave equation with a weak pull to level: a footstep only pushes water
down, and without the pull its hollow would stay.

## Physics

`bevy_rapier3d` does the work, and `glyphs_physics` adds what it lacks. Physics steps in
`FixedPreUpdate`, so the game's systems in `FixedUpdate` see where things ended up.
Characters walk in `FixedPostUpdate`, in the update that steers them. Frames glide
between updates as they do for everything else.

Characters feel gravity only in the air. On the ground the controller keeps their feet
down, and pressing them into the floor as well made them lose whole steps. A character
in the air is neither snapped to the ground nor lifted over steps, so a jump keeps its
arc.

Water splits each moving body into a few cells and lifts every wet one by the weight of
the water it pushes aside. That also rights a body or tips it over. The lift is worked
out for where a cell will be after the step, since light bodies would bob forever
otherwise. The waves that rock things are a formula on the CPU, apart from the ripples
on the GPU, which no update can read back.

Zones are not bodies. After each step, every zone asks Rapier's search tree what
overlaps it and compares the answer with the last one. Characters and bodies at rest
count that way, which Rapier's own sensors leave out by default, and rays pass through.

A joint is an entity, so a light or a zone moves with the joint it is a child of, and a
sword hits where it is drawn. Bevy animates in `PostUpdate`, so a zone on a joint is one
update behind the clip. A zone looks once in each step and not in between, so a fast
blade needs a region wide enough to leave no gaps.

## Without a window

`Offscreen` plays an app and returns pictures, frame times and glyph counts. The
rendering tests, and the demo's `snapshot` and `benchmark`, all use it.

## Layers of the code

`glyphs_ui` and `glyphs_physics` depend on `glyphs`, which knows neither. Inside
`glyphs`:

`scene` (what exists) -> `render` (how it is drawn) -> `plugin` (reads the ECS and gives
the renderer one `Moment` for each frame).

`glyph`, `material`, `model` and `picture` are used by both `scene` and `render`.
`picture` is the flat list of characters that `glyphs_ui` fills in. `glyphs_ui` never
touches the GPU. [BEVY.md](BEVY.md) tells why Bevy's own drawing is left out.
