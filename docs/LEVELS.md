# Levels and open worlds

The design for levels that come and go while playing. Nothing here is built yet. Start at
[Steps](#steps), and read [Notes for building it](#notes-for-building-it) first.

## The idea

**A `Level` is filled with the same verbs as a `World`, on any thread. Then it is added to
the world whole, and removed whole.**

Everything else follows from that:

- A level can come from Blender, from code, or from both.
- Doors remove one level and add another.
- An open world is many levels side by side. `Tiles` adds and removes them around the
  player.

What a game adds once at the start stays outside levels: materials, fields, bursts, the
sky, the wind, the hero. All levels share the materials by name, so two levels with
different water need two names, such as `pond water` and `cave water`.

## Fill a level

```rust
fn dungeon() -> Result<Level, DungeonError> {
    let mut level = Level::load("levels/dungeon.blend")?;
    level.make_solid_except(&["water"])?;
    for torch in level.markers_named("Torch") {
        let at = torch.transform.position;
        let radius = torch.properties.number("radius")?;
        let light = Light::at(at).reaching(radius).with_shadows();
        level.add_light(torch.name.clone(), light);
    }
    for exit in level.markers_named("Exit") {
        level.add_zone(exit.name.clone(), Zone::from_marker(&exit)?);
    }
    let barrel = Model::load("models/barrel.blend")?;
    for spot in level.markers_named("Barrel") {
        let object = Object::actor(barrel.clone()).placed(spot.transform);
        let piece = level.spawn("barrel", object);
        let shape = Shape::Hull;
        level.add_body(piece, &Body::Moving { shape, kilograms: 50.0 })?;
    }
    Ok(level)
}
```

| `Level` | Like `World` | Does |
| --- | --- | --- |
| `new()` | | an empty level, for one made in code |
| `load(path)` | | reads a `.blend`, `.glb` or `.gltf` |
| `spawn(name, object) -> PieceId` | `spawn` | adds an object |
| `piece(name) -> Option<PieceId>` | | finds an object, such as one from Blender |
| `despawn(piece)` | `despawn` | takes one out |
| `add_body(piece, &body)` | `add_body` | an object from Blender that can now move becomes an actor |
| `make_solid_except(passable)` | | a `Body::Solid` for every object that has no body. Faces with a `passable` material stop nothing |
| `add_light(name, light)` | `add_light` | |
| `add_swarm(roots, rule)` | `swarms.add` | |
| `roots_on(material, per_square_metre, seed)` | | roots over every face with a material |
| `ground_at(material, at) -> Option<Vec3>` | | the highest point at a spot on faces with a material. `None` if there are none |
| `add_water(name, water)` | `add_water` | |
| `add_zone(name, zone)` | `add_zone` | |
| `add_marker(marker)` | | what an empty does in Blender |
| `marker(name)`, `markers_named(prefix)` | | the latter gives a `Vec`, so the level can change meanwhile |

- Places count from the level's own centre. `add_level` moves them to where they end up.
- A name that is taken gets a number, as in Blender: `barrel`, `barrel.001`. Objects,
  lights, water, zones and markers each have their own names, so a zone can have the name of
  its marker.
- A level knows no ids of a world, so it uses a `Model` where the world uses a `ModelId`:
  `Object::actor(model)` takes either.
- `Model` and `Level` become cheap to clone, and clones share their meshes and textures.
  Load `tree.blend` once, and a hundred levels can use it.
- The slow work happens right here: reading files, building collision shapes, scattering
  grass, shrinking textures. Adding the level afterwards is quick.

To stand things on hills, ask for the ground. It takes a material, like `roots_on`, so a tree
never lands on top of another tree:

```rust
if let Some(ground) = level.ground_at("turf", vec2(4.0, -2.0)) {
    level.spawn("tree", Object::scenery(tree.clone()).at(ground));
}
```

## Load it in the background

```rust
self.next = Loading::start(dungeon);

// In each update:
if let Some(level) = self.next.take() {
    self.enter(world, level?)?;
}
```

| `Loading<T>` | Does |
| --- | --- |
| `default()` | nothing is loading |
| `start(function)` | runs it on another thread |
| `take() -> Option<T>` | the result, once, as soon as it is there |
| `wait() -> Option<T>` | waits for the result |
| `is_busy()` | for a loading screen |

It works for anything slow, not only for levels. A panic in the function comes out of
`take`. Starting another one forgets the first, which still runs to its end.

## Add and remove it

```rust
let cave = world.add_level(&level, Vec3::ZERO)?;
world.remove_level(cave);
```

| `World` | Does |
| --- | --- |
| `add_level(&level, at) -> Result<LevelId, UnknownMaterial>` | adds everything, moved by `at`. The same level can be added many times |
| `remove_level(id)` | removes everything, and frees the models and textures that only it used |
| `level(id) -> Option<LevelView>` | looks things up. `None` once the level is gone |
| `add_to_level(id, \|world\| ..) -> Option<T>` | whatever the function adds goes away with the level. Does nothing once the level is gone |
| `remove_model(id)` | for models that the game added itself, which stay until then |

An unknown material is found before anything is added, so a level is never half there.

`LevelView` has `object(name)`, `objects_named(prefix)`, `zone(name)`, `water(name)`,
`light(name)`, `marker(name)` and `markers_named(prefix)`. Its markers are where they ended
up in the world. Those of the `Level` itself are where Blender had them.

`cast_ray` finds a new level at once, and no longer only after the next update.

`add_to_level` is for what needs a world, such as a monster with joints and zones:

```rust
let dragon = world.add_to_level(cave, |world| Dragon::spawn(world, model, lair.transform));
```

It covers what is added inside the function, not what the dragon adds later. So a zone or
light on a joint now goes away with its object. Materials never belong to a level: add the
dragon's at the start.

### A door

The place and its level load together. The old level goes only when the new one is ready, so
the game can fade out or show a loading screen meanwhile.

```rust
fn open(&mut self, place: Place) {
    self.next = Loading::start(move || (place, place.level()));
}

fn update(&mut self, world: &mut World, hero: ObjectId) -> Result<(), DungeonError> {
    let Some((place, level)) = self.next.take() else {
        return Ok(());
    };
    let level = level?;
    self.leave(world);                                  // saves its memory, then removes it
    let id = world.add_level(&level, Vec3::ZERO)?;
    if let Some(memory) = self.memories.get(&place) {
        world.recall(id, memory);
    }
    self.here = (place, id);
    world.sky = place.sky();
    bring(world, hero, id);                             // teleports the hero and the camera
    Ok(())
}
```

## An open world

```rust
fn land(tile: Tile, tree: &Model) -> Result<Option<Level>, LandError> {
    match (tile.x, tile.y) {
        (0, 0) => Ok(Some(village()?)),
        (-20..=20, -20..=20) => Ok(Some(wilderness(tile, tree)?)),
        _ => Ok(None),
    }
}

let tree = Model::load("models/tree.blend")?;
let mut tiles = Tiles::new(32, move |tile| land(tile, &tree)).reaching(70.0);
let changes = tiles.fill(world, start);
```

The world is a board of square tiles, here 32 metres wide. `land` makes one, in the
background. `None` means that there is nothing. Tile (0, 0) has its middle at the world's
origin, and each level is made around its own middle.

```rust
fn update(&mut self, world: &mut World, ..) {
    for change in self.tiles.follow(world, hero_position) {
        match change {
            TileChange::Came { level, .. } => self.goblins.move_in(world, level),
            TileChange::Leaves { level, .. } => self.goblins.move_out(level),
            TileChange::Failed { tile, error } => log::error!("{tile:?}: {error}"),
        }
    }
}
```

| `Tiles<E>` | Does |
| --- | --- |
| `new(side, source)` | `side` is in whole metres, at least 8. `E` is the error of `source` |
| `reaching(metres)` | how near the edge of a tile has to be for it to come. At least as far as the camera sees |
| `lingering(metres)` | how much further away it has to be to leave, so it does not come and go at the border |
| `follow(world, point) -> Vec<TileChange<E>>` | call it in every update. Adds at most one tile each time, the nearest first |
| `fill(world, point) -> Vec<TileChange<E>>` | waits until all tiles in reach are there: at the start, after a long teleport, in tests |
| `clear(world) -> Vec<TileChange<E>>` | all tiles leave, such as behind a dungeon's door |
| `has_arrived(point) -> bool` | whether the ground is there yet. Hold the player back if not |
| `memory(world)`, `recalling(memory)`, `forgetting()` | see "What a place remembers" |

- **A tile stays while it, or anything that came with it, is in reach.** So a crate that the
  player pushes three tiles away does not vanish, and there are never two of it. It also
  comes back when the player returns to the crate and not to the tile.
- **Crates and the like hold still where the ground has not arrived**, instead of falling.
- **A tile that `Leaves` is still there until the next update begins**, so the game can look
  at it one last time.
- **A tile that fails is reported once and counts as empty ground that has arrived.** It is
  tried again when it next comes into reach.
- **`Offscreen` waits for tiles**, so tests and snapshots come out the same each time.

`Tile` has `x`, `y`, `middle()` and `area()`, for code that makes hills which have to meet
at the seams.

### Fields

A field is a window of 256 x 256 cells. It now moves:

```rust
world.fields.follow(self.trampling, hero.truncate());
```

It moves by whole cells and keeps what is still inside. What comes in starts at rest. A
field fades out towards its edge, so make it as wide as the screen shows.

## Textures

There is no number of textures to keep in mind. Today a world ends with an error at the
256th. That number is ours: it is the least that WebGPU promises, and an RTX 2070 SUPER
allows 2048.

- **As many as the graphics card allows.** The engine already asks for the card's own limits.
  `MOST_LAYERS` in `texture_pool.rs` is what stops at 256.
- **Only what is loaded counts.** A level's textures go when it goes.
- **The same picture counts once**, also when 20 Blender files each have their own copy.
- **Running out never stops the game.** A texture without room is drawn as its average
  colour, with a warning in the log. `TooManyTextures` goes away.

Memory is then the real limit. A texture takes 1.4 MB at 512 x 512, so 500 take 0.7 GB and
2047 take 2.9 GB. Glyphs show a texture averaged over about half a glyph, so if memory
gets tight, 256 x 256 would take a quarter of that. Compare pictures before choosing it.

## What a place remembers

```rust
// Before it is removed:
if let Some(level) = world.level(cave) {
    self.memories.insert(Place::Cave, level.memory());
}
// After it is added again:
if let Some(memory) = self.memories.get(&Place::Cave) {
    world.recall(cave, memory);
}
```

A `LevelMemory` holds where the level's own objects are now and which are gone, compared
with the `Level` as it was made. It can be saved with serde. It does not hold speeds,
animations or what `add_to_level` added.

It knows objects by name. One that the level no longer has is ignored, so renaming objects
makes old saves forget them.

For a level behind a door this is up to the game: without `recall`, it starts afresh.
`Tiles` remembers by itself, unless it is made with `forgetting()`. `tiles.memory(world)`
gives everything, for a saved game, and `Tiles::new(..).recalling(memory)` carries on from
there.

What the engine does not know, such as a goblin's health, the game keeps itself. `Leaves` is
the time to do so.

## What changes inside

| Today | Then |
| --- | --- |
| Adding a model uploads all meshes again | it uploads its own into free room, also for textures. Growing copies on the graphics card, so the CPU keeps no copy |
| Meshes and textures stay for good | they go with the last level that uses them, or with `remove_model` |
| The sun's shadow map draws every object | only those whose shadow can reach the picture |
| Each glyph asks every lamp in the world | only lamps that reach the picture |
| Every skeleton is posed in each frame | only those that can be seen or cast a shadow into the picture |
| Every blade in the world is placed in each frame | swarms that are off the screen are skipped. `SwarmRule::reach` says how far glyphs stray from their roots, 4 metres unless the game says otherwise |
| Roots hold their place in the world | they are packed in the `Level` and moved by its place, so copies share them |
| The first swarm of a kind stops the frame while its shader compiles | it compiles in the background, and the swarm shows when it is done. `Offscreen` waits |
| Surfaces pick their characters by the object's place in the list | by its id. Otherwise the rest of the picture would flicker when a level comes or goes |
| A new body is hidden from `cast_ray` until the next update | it is found at once |
| The 256th texture ends the game | see [Textures](#textures) |
| `add_level` gives a map of names | it gives a `LevelId` |

## What it does not do

- Turn levels. They can only be moved, because water, zones and grass are lined up with the
  axes.
- Cut one large Blender file into tiles.
- Smooth seams for rolling things. Physics smooths the joins inside one mesh, so a barrel
  may catch where two tiles meet. A test in step 4 will show how bad it is.
- Worlds of more than tens of kilometres. Positions are `f32`, whose smallest step is 1 mm
  at 16 km from the origin. A pixel covers about 1 cm when zoomed in. Regions with
  positions of their own would allow more, but every position in a game would become a
  pair. Step 1 checks that 16 km holds up.
- Far, simplified versions of tiles. The camera looks down and sees no horizon.

## Steps

Each ends with the tests, clippy and something to look at.

1. `Level` verbs, `LevelId`, removing, freed memory, textures without a limit, steady
   characters. The courtyard moves over to it. Also the check at 16 km: draw the same scene
   there and at the origin, and compare shimmer while panning, a walking character, and
   crates coming to rest.
2. `Loading`, `LevelMemory`, and a door into a small dungeon.
3. Skip what is far away. Measure with many copies of the courtyard.
4. Moving fields and `Tiles`. An example with a large generated world.

## Notes for building it

What was found while designing, with the places in the code.

- **Steady characters.** `add_objects` in `frame_scene.rs` numbers the visible objects
  0, 1, 2, and `anchors.wgsl` seeds characters from that number. Use the index of the
  `ObjectId` instead.
- **Rays.** `cast_ray` misses a new body until the next step. Calling
  `broad_phase.set_aabb(&parameters, handle, collider.compute_aabb())` after inserting it
  fixes that. Tried with Rapier 0.36.1: rays find it, things rest on it, and removing it
  works.
- **Half a level.** Today's `add_level` leaves models behind when a later one has an unknown
  material. Check all of them first.
- **Meshes.** `mesh_pool.rs` uploads everything again whenever a model is added.
- **Textures.** `texture_pool.rs` knows textures by their `Arc` address. Use a hash of the
  size and texels. `levels` there does the slow shrinking, and belongs on the loading thread.
- **Roots.** `swarm_pass.rs` packs them on the main thread. A 32 metre tile with the
  courtyard's grass has about 164,000. The level's place goes into `SwarmRecord`.
- **`ground_at`** gets called for each tree, so it must not search all triangles each time.
- **Zones and lights on a joint** have to go with their object. `game/src/strike.rs` adds its
  zone in the middle of a bite, which would otherwise stay after its level is removed.
- **Materials** are stored anew by each `materials.add`. `Dragon::spawn` adds its own, so move
  those to the start before a dragon can come back twice.
- **Memory** is applied to the level in the world and never to the `Level`. Otherwise the
  second visit finds nothing missing, and a smashed barrel returns on the third.
- **Far from the origin.** The shaders multiply whole world positions by the camera's matrix,
  which rounds more the further out it is. If step 1 shows shimmer there, subtract the
  camera's position before drawing. The API stays as it is.
- **Moving fields** end in a hard edge today: `field` in `frame.wgsl` gives 0 outside.
- **Tiles loading at once** need a limit, because each `.blend` that is not cached starts a
  Blender.
- **Tests.** The `rendering` tests sometimes hang when they all run at once, also before this
  work. `cargo test --workspace -- --test-threads 2` avoids it.
