# Design

A game engine that draws 3D worlds as text. A hidden 3D render supplies depth,
colour, light and surface data. Shaders turn that data into glyphs, and only
glyphs reach the screen, on black.

The picture should read as ASCII in a terminal first. Most of it is a strict
character grid. The glyphs that leave the grid (grass, outlines, sparks, cloth)
are what make it more than that.

## Coordinates and camera

- 1 unit is 1 metre. Right-handed, z up, as in Blender. Models face -Y.
- The camera is orthographic, turned 45 degrees and tilted 35 degrees down by
  default. `Projection::Orthographic` holds the zoom.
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

## The page and the zoom

Zooming is like coming closer to a printed page: the same glyphs in the same places, only
larger. So there are two kinds of pixels. Steps 1 to 5 work on a page that always has
`Camera::full_size_zoom` pixels to a metre. The halo and the text are drawn into the picture,
which has the pixels of the screen, and a `Placement` says where the page lands there. The
atlas holds letters at four times their size, so they stay sharp when magnified.

The page shows more of the world than the screen, enough for a zoom of three quarters of the
usual one. Within that range zooming touches nothing on the page. Further out a larger page
is made, up to half the usual zoom. Beyond that there are fewer glyphs, because a page of the
whole world would not fit in memory. The demo stops at three quarters, where the smallest
glyphs can still be read.

A point of the still world is always on a whole pixel of the picture, so panning does not
shimmer at any zoom. Things that move snap to the page's pixels, which are coarse on a
magnified screen. Their glyphs are then nudged on to the nearest pixel of the screen.

## Where glyphs go

Characters follow shape too: `line_character` picks `/ \ | - _` along a joint or a
plank, so lines on a surface read as lines while staying on the grid.

Every material has a `Look`: a cell size, a layout and an outline.

- `Layout::Grid`: upright rows and columns, pinned to the object's origin on
  screen. Still scenery shares one grid. It is pinned to the world while the camera
  pans, and to the point the camera looks at while it turns, so it never races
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
The zoom changes nothing about the glyphs, see below.

A glyph's `scale` takes 4 spare bits, in steps of a quarter of a doubling. The atlas holds
letters at four times their size, so they stay sharp when they grow. Only glyphs at their
usual size sit on whole pixels, so scaling is for things that move.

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

A panel is a small terminal: a canvas of cells in one letter size, with one character to a
cell. Overlapping text cannot be expressed, and lines that meet become one character, such
as `├`. Panels stand on one grid, so their frames line up. Only a panel that is being
dragged leaves it: it follows the cursor by pixels in every frame, and settles on the
nearest cell when it is let go.

`Game::ui` describes every panel anew in each update. The widgets are then laid out, widths
before heights because text wraps, so sizes may depend on what comes later. Answers to
"was this clicked" come from the places of the last update, which is also what the player
saw. The glyphs go to the graphics card only when they change. Frames between updates cost
nothing, even while the camera moves, unless a panel is being dragged or stands above a
point in the world. Those panels are moved in every frame.

Backdrops only take light away from what is below, so nothing but glyphs reaches the
screen. Panels are drawn from the lowest up, each with its backdrop, its portraits and its
characters.

A portrait is not a second renderer. The page has a shelf below the world that no screen
shows. The object is drawn there, moved so that the world's camera sees it as the portrait
wants. Every pass then treats it like the world, and the text pass shows that part of the
page in the panel at its usual size, whatever the zoom. Its glyphs go
to the end of the glyph buffer, because they are drawn later, with their panel. Shaders
see its positions and normals in the portrait's own axes, so it looks the same wherever the
world's camera is.

## Wind and water

`World::wind` drives one field of gusts that `wind_at` reads anywhere, so grass and
cloth sway together. Gusts travel with the wind. How far they have come is added up over
time, so they do not jump when the wind changes.

Grass is a swarm with one stroke for each blade, over islands of letters that keep to the
grid. A field treats the blades as springs: they bend in a gust and swing on after it.
Strokes keep their size when the camera comes closer, so more of them grow in.
A blade whose root lies under something thin, such as the path, is left out.

Fields are 256 x 256 cells over an area of ground, stepped on the GPU. The ripples
follow the wave equation with a weak pull to level: a footstep only pushes water
down, and without the pull its hollow would stay.

## Physics

Rapier does the work in `scene/physics`, and none of its types leave that folder. Each
tick steps physics first and runs the game's update after it, so the game sees where
things ended up. Objects the game moved take their bodies along; moving bodies then take
their objects along. Frames glide between ticks as they do for everything else.

Characters feel gravity only in the air. On the ground the controller keeps their feet
down, and pressing them into the floor as well made them lose whole steps. A character
in the air is neither snapped to the ground nor lifted over steps, so a jump keeps its arc.

Water splits each moving body into a few cells and lifts every wet one by the weight of
the water it pushes aside. That also rights a body or tips it over. The lift is worked out
for where a cell will be after the step, since light bodies would bob forever otherwise.
The waves that rock things are a formula on the CPU, apart from the ripples on the GPU,
which no update can read back.

Zones are not bodies. After each step, every zone asks Rapier's search tree what overlaps
it and compares the answer with the last one. Characters and bodies at rest count that
way, which Rapier's own sensors leave out by default, and rays pass through.

`scene/joint.rs` works out where a joint is. Lights, zones and the renderer all use it, so
a sword hits where it is drawn. A zone looks once in each step and not in between, so a
fast blade needs a region wide enough to leave no gaps.

## Without a window

`Offscreen` plays a game and returns pictures, frame times and glyph counts. The
rendering tests, `game snapshot` and `game benchmark` all use it.

## Layers of the code

`app` (window, input, clock) -> `scene` (what exists) -> `ui` (panels over it) ->
`render` (how both are drawn). `asset`, `glyph` and `material` are used by both `scene` and `render`.
`scene` and `ui` never touch the GPU.
