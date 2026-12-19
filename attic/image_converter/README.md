# Image converter

Turns a PNG into glyph art: a JSON file of characters with positions and
colours. It is the image-to-glyph converter of the first engine, rescued as a
standalone crate. It does not depend on the engine, and it is not part of the
root workspace.

## Run

```sh
cargo run --release --manifest-path attic/image_converter/Cargo.toml -- \
  in.png out.json --preview preview.png
```

The font is `assets/fonts/JetBrainsMono-Regular.ttf`, compiled in by relative
path, so build from inside this repository. Use a release build: building the
font atlas is slow in debug.

| Option | Meaning |
|---|---|
| `--columns N` | Width in characters. Default: image width / 4, at most 320 |
| `--characters TEXT` | Characters to choose from. Default: printable ASCII |
| `--brighten AMOUNT` | 0 to 1. 0 keeps dark colours dark, 1 draws every glyph at full brightness. Default: 0 |
| `--glow AMOUNT` | Glow strength of the brightest cells, 0 for none. Default: 0.6 |
| `--match METHOD` | `density` shades by ink, `shape` also follows edges with `/ \| _`. Default: `density` |
| `--detail N` | Add up to N glyphs off the grid where the grid misses detail. Default: 0 |
| `--edges N` | Add up to N line characters along edges. Default: 0 |
| `--preview PATH` | Also draw the art to a PNG, without glow |

The preview is drawn on the CPU from the font atlas, in glyph order, on a
black background. Glow is stored in the JSON but not drawn.

## How it converts

- **Base layer (z = 0).** One glyph per cell of a grid shaped like the font's
  character box. A cell's colour is its average, in linear light. Its
  character is the one whose ink best matches the cell's brightness
  (`density`) or pattern (`shape`, by SSIM on an 8 x 18 grid). Cells that are
  almost transparent, or match a space, get no glyph. Cells above 60%
  brightness glow.
- **Edges (z = 1).** `--edges` finds edges with a Sobel gradient and places
  straight line characters along them, strongest first, when that cuts the
  difference from the image.
- **Detail (z = 2).** `--detail` draws the layers so far on a canvas, finds
  the spots that differ most from the image, and tries every character there,
  nudged a little, keeping the best. Detail glyphs never darken what they
  cover.

The pivot is the bottom centre of the image. Ids count from 1 in file order.

## Glyph JSON

```json
{
  "version": 1,
  "frames": [
    { "duration_ms": 1000, "glyphs": [
      {"id":1,"char":"@","pos":[0.0,1.0,0.0],"colour":"#ffcc00","glow":0.6},
      {"id":2,"char":"/","pos":[-0.5,0.0,0.0],"colour":"#aaaaaa"}
    ]}
  ]
}
```

The converter writes one frame and one glyph per line.

| Field | Always written | Meaning |
|---|---|---|
| `id` | yes | Counts from 1 in file order |
| `char` | yes | One Unicode character |
| `pos` | yes | `[x, y, z]` relative to the pivot. 1 unit is one character tall, y points up, z is the layer |
| `colour` | yes | `#rrggbb` or `#rrggbbaa`, sRGB |
| `scale` | no | Left out when 1 |
| `rotation` | no | Degrees, left out when 0 |
| `glow` | no | Glow strength, left out when 0 |
| `glow_colour` | no | Left out when it equals the colour |
| `background` | no | Left out when none |

Glyphs are listed from the lowest z up. The converter only writes `scale`
1, `rotation` 0, no `glow_colour` and no `background`.

## Dropped from the engine version

Reading JSON back (`GlyphArt::load` and `parse`), pivots in the file, the GPU
preview, `index_of`, `cell_world_size` and `anchor` on the font atlas, and
`parse_hex`.
