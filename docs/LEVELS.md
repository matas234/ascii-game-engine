# Open worlds

Levels that come and go are built, and the [guide](GUIDE.md#fill-a-level) tells how to
use them. This is the design for what is not: an open world made of many levels side by
side.

## What is there

- A level is one entity with everything below it, so it comes and goes whole. Meshes and
  textures go with the last thing that uses them.
- The same file can be spawned many times, and the copies share its meshes.
- `LevelMemory` puts a level back as it was left.
- Pictures are as still 16 km out as at the origin, and crates rest as they do there.
  Tests check both. Put each level's things below its root, so that their own places
  stay small.

## The idea

The world is a board of square tiles, such as 32 metres wide. The game has a function
that says which level belongs on a tile, if any. A plugin spawns the tiles around the
player and despawns those that are far away.

How it should behave:

- **A tile stays while it, or anything that came with it, is in reach.** So a crate that
  the player pushes three tiles away does not vanish, and there are never two of it.
- **A tile leaves a little further out than it comes**, so it does not come and go at
  the border. It comes at least as far away as the camera sees.
- **At most one tile is added in an update**, the nearest first.
- **Crates and the like hold still where the ground has not arrived**, instead of
  falling. The game can ask whether ground has arrived, to hold the player back.
- **The game hears of each tile that came, and of each that is about to leave** while it
  is still there.
- **A tile that fails is reported once and counts as empty ground.** It is tried again
  when it next comes into reach.
- **Tiles remember by themselves**, and everything they know can be saved.
- **`Offscreen` waits for tiles**, so tests and snapshots come out the same each time.

Few tiles may load at once, because each `.blend` that is not cached starts a Blender.

## What has to change for it

| Today | Then |
| --- | --- |
| The sun's shadow map draws every object | only those whose shadow can reach the picture |
| Each glyph asks every lamp in the world | only lamps that reach the picture |
| Every skeleton is posed in each frame | only those that can be seen or cast a shadow into the picture |
| Every blade in the world is placed in each frame | swarms that are off the screen are skipped. A `SwarmRule` says how far glyphs stray from their roots |
| The first swarm of a kind stops the frame while its shader compiles | it compiles in the background, and the swarm shows when it is done |
| A field stays where it was added, and ends in a hard edge | it follows the player by whole cells, keeps what is still inside, and fades out towards its edge |

Also worth having: the highest point of a material at a spot, to stand things on hills.

## Textures

A texture takes 1.4 MB at 512 x 512, so 500 take 0.7 GB. Equal pictures count once, also
when they come from different files. Glyphs show a texture averaged over about half a
glyph, so if memory gets tight, 256 x 256 would take a quarter of that. Compare pictures
before choosing it.

## What it will not do

- Turn levels. They can only be moved, because water, zones and grass are lined up with
  the axes.
- Cut one large Blender file into tiles.
- Smooth seams for rolling things. Physics smooths the joins inside one mesh, so a
  barrel may catch where two tiles meet. A test will show how bad it is.
- Worlds of more than tens of kilometres. Positions are `f32`, whose smallest step is 1
  mm at 16 km from the origin.
- Far, simplified versions of tiles. The camera looks down and sees no horizon.

## Steps

1. Skip what is far away. Measure with many copies of the courtyard.
2. Moving fields.
3. Tiles, and an example with a large generated world.
