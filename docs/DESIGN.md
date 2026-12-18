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
  default. `Camera::pixels_per_metre` sets the zoom.
- The camera and every moving object snap to whole pixels on screen. A still
  world then rasterises to the same pixels wherever the camera goes, so glyphs
  do not shimmer. This is the reason for the orthographic default.

## How a frame is drawn

1. **Fields**: 2D simulations on the GPU (water waves, trampled grass).
2. **Shadow map** for the sun.
3. **Geometry**: the 3D scene into a G-buffer: instance id, base colour, normal,
   surface coordinates and depth. Mirrors draw the reflected scene into the same
   buffer behind a stencil, so reflections become glyphs like anything else.
4. **Anchors**: a compute pass finds the pixels where a glyph belongs.
5. **Glyphs**: one compute pass per material kind turns anchors into glyphs. Light
   is worked out here, per glyph and not per pixel, which is what makes it cheap.
   Outlines and swarms add their own glyphs to the same buffer.
6. **Text**: one indirect draw of all glyphs, then bloom.

No step reads back to the CPU, and CPU cost does not depend on the glyph count.

## Where glyphs go

Every material has a `Look`: a cell size, a layout and an outline.

- `Layout::Grid`: upright rows and columns, pinned to the object's origin on
  screen. Still scenery shares the world's origin. This is the bulk of a picture.
- `Layout::Surface`: a lattice in the surface's own uv, so glyphs ride on it as it
  bends and turns. Where the surface shrinks on screen, every second glyph
  fades out, so the spacing stays even and nothing pops.
- **Outlines** sit on silhouettes and creases. They keep to the object's rows but
  slide freely along them, so a contour is exact.
- **Swarms** are free points: blades of grass, fireflies, rain. Each is placed by a
  WGSL function of its root, its seed and the time.

A glyph's size on screen never changes with distance or zoom. Materials pick from
four sizes, so a hero can be drawn finer than the floor.

A glyph is cut where something nearer covers it, with a thin dark gap around it.
Glyphs blend by taking the brighter one, so their order does not matter and cannot
flicker.

## Materials

A material is a Rust struct with the settings and a WGSL file with up to three
functions: `displace` (per vertex), `paint` (per pixel) and `glyph` (per glyph).
The settings derive generates the matching WGSL struct.
In WGSL, `'#'` is a character and `" .:-=+*#"` a ramp of them.

## Layers of the code

`app` (window, input, clock) -> `scene` (what exists) -> `render` (how it is
drawn). `asset`, `glyph` and `material` are used by both `scene` and `render`.
`scene` never touches the GPU.
