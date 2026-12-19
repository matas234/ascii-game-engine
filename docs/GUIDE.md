# Guide

How to make things with the engine. `game/` uses all of it, so each section names a file
to copy from.

- [The world](#the-world)
- [Materials](#materials)
- [Swarms](#swarms)
- [Bursts](#bursts)
- [Fields](#fields)
- [Physics](#physics)
- [Models and levels](#models-and-levels)
- [Panels](#panels)
- [Without a window](#without-a-window)

## The world

A game implements `Game` and changes its `World` 60 times a second. The engine draws as
often as it can and glides between those changes.

1 unit is 1 metre and z is up. The camera looks down at an angle without perspective:
`world.camera` has its `focus`, `yaw`, `pitch` and `projection`. The picture glides to
where an update puts it. `world.teleport_camera(camera)` moves it at once.

Use `Object::scenery` for what stays put and `Object::actor` for what moves. Scenery
shares one character grid, so pieces line up. An actor carries its own grid along.

`world.wind` is a `Wind` with a `direction`, `strength`, `gusts`, `volatility` and
`gust_size`. Change it at any time. Press G in the demo to try them.

## Materials

*Copy from `game/src/materials.rs` and `game/shaders/materials/`.*

A material is a struct of settings and a WGSL file. `#[derive(Settings)]` writes the
matching WGSL struct, so the shader reads `settings.size` with no binding code.

```rust
#[derive(Settings)]
struct Scales {
    size: f32,
}

impl Material for Scales {
    const SHADER: Shader = shader!("shaders/materials/scales.wgsl");

    fn look(&self) -> Look {
        Look::new(CellSize::Small).outlined(Outline::Silhouette)
    }
}
```

`world.materials.add("scales", Scales { size: 0.3 })` then draws everything that Blender
calls `scales`. Add materials before the models that use them.

`Look` sets four things:

| Part | Choices |
| --- | --- |
| Size of the glyphs | `Tiny` 4x6, `Small` 6x10, `Regular` 10x16, `Large` 14x24 pixels |
| Layout | on the screen's grid, along the surface, or bare |
| Outline | none, the silhouette, or every crease |
| Mirror | the surface shows the world reflected |

The shader has up to three functions:

| Function | Runs for | Use it to |
| --- | --- | --- |
| `displace(vertex, settings)` | each vertex | move the surface, such as a cape |
| `paint(pixel, settings)` | each hidden pixel | change colour and normal |
| `glyph(surface, settings)` | each glyph | pick character, colour, glow and turn |

`surface` knows its `position`, `normal`, `uv`, `colour`, `light`, `seconds` and a
`seed` that stays with the glyph. The full list is in
`engine/src/render/shaders/surface_glyphs.wgsl`.

Glyphs have that size at 64 pixels to a metre, or at what `world.camera.full_size_zoom`
says. The zoom magnifies them from there and changes nothing else, so limit how far a player
can zoom out while the smallest ones can still be read. In shaders, pixels are those at that
usual size. A perspective camera always shows glyphs at their usual size.

In WGSL, `'#'` is a character and `" .:-=+*#"` is a ramp from dark to bright, at most 24
characters long. These helpers cover most needs:

- **Characters**: `shaded(ramp, surface)`, `lit(character, surface)`, `pick(ramp,
  share)`, `glyph_of(character, colour)`, `no_glyph()`
- **Lines on a surface**: `is_on_line`, `line_character`
- **Light**: `light_at`, `openness`, and `trace`, which finds what a ray hits on screen
- **Motion and chance**: `wind_at`, `field`, `field_slope`, `noise`, `cloudy_noise`,
  `random`

A shader that does not compile is an error that names its file. Debug builds reload a
shader when you save it.

## Swarms

*Copy from `game/src/swarms.rs`.*

A swarm is many free glyphs: grass, rain, sparks. Scatter `Root`s over a model with
`Root::on_model` or through a box with `Root::in_box`, then write a `SwarmRule` whose
shader has `place(root, settings)` and `glyph(mote, settings)`. The position comes from
the root, its seed and the time, so a swarm costs the CPU nothing per frame.

Glyphs that overlap shine through each other. Set a glyph's `solid` to make it hide what
is behind it. `is_covered(root)` tells whether something thin lies over a root, such as a
path over grass.

## Bursts

*Copy from `game/src/bursts.rs`.*

A burst is a puff of free glyphs that fly off when something happens: a splash, dust,
sparks. Write a `BurstRule`, add it once, then set it off as often as you like.

```rust
let sparks = world.bursts.add(Sparks { glow: 1.5 });
let shower = Burst { position, velocity: Vec3::Z * 1.5, spread: 4.5, count: 40 };
world.bursts.set_off(sparks, shower);
```

- The shader has `place(particle, settings)` and `glyph(mote, settings)`.
- A particle knows its `origin`, its own `velocity`, its `age` in seconds and the `share`
  of its life that is over.
- `thrown(particle, gravity, drag)` tells where it has fallen to.
- 256 bursts of one kind can fly at once. After that the oldest one ends early.

Any shader can set a glyph's `scale`, from 0.25 to 3.4. Use it for things that shrink or
grow, and leave it alone on surfaces, where the grid should stay even.

## Fields

*Copy from `game/src/fields.rs`.*

A field is a 2D simulation over a patch of ground: ripples, trampled grass, footprints.
A `FieldRule`'s shader has one function, `step(at, here, settings)`. Games stir a field
with `world.fields.stamp`, and materials read it through a `FieldId` in their settings.
There is room for 16.

## Physics

*Copy from `game/src/props.rs` and `game/src/hero.rs`.*

```rust
world.add_body(wall, &Body::Solid { passable: &["foliage"] })?;
world.add_body(chest, &Body::Moving { shape: Shape::Hull, kilograms: 18.0 })?;
world.add_body(knight, &Body::Character(Capsule { radius: 0.3, height: 1.8 }))?;
```

| Body | Does |
| --- | --- |
| `Solid` | has the exact triangles of its model, and follows the object |
| `Moving` | falls, tumbles and can be pushed |
| `Character` | goes where `world.walk` takes it, climbs steps up to 0.4 m, shoves things |

Call `world.walk(knight, velocity)` in every update, also to stand still, because it
lets the character fall. `world.jump(knight, 1.0)` before that call launches its feet one
metre up. It only works from the ground, and `walk` tells whether that is where the
character stands.

- `world.cast_ray` finds the first body in a direction.
- `world.touches` lists what began to touch since the last update.
- `world.push` knocks a moving body, and `world.velocity` tells how fast one goes.

A body keeps the shape it was given, so an animated model collides in its rest pose.

### Water

*Copy from `game/src/pond.rs`.*

`world.add_water(Water { area, level, swell })` makes moving bodies float. The weight of a
body against its size decides how deep it lies, at 1000 kilograms to a cubic metre of
water, and what is heavier sinks. `swell` is how far slow waves lift things, in metres.
`world.submerged(chest)` tells the share of a body that is under water. Use it to stir
ripples, as the demo's crates do.

Water has no looks of its own. Draw a surface at the same level.

### Zones

*Copy from `game/src/chapel.rs`.*

A zone is a box or a ball that stops nothing and notices the characters and moving
bodies in it.

```rust
let size = vec3(4.0, 4.0, 3.0);
let chapel = world.add_zone(Zone::at(middle, Region::Box { size }));
```

- `world.crossings` lists what went `Way::In` or `Way::Out` since the last update.
- `world.objects_in(chapel)` lists what is inside now.

To place one in Blender, add an empty with a `radius`, or with a `size` of three numbers,
and pass its marker to `Zone::from_marker`.

### Swords and jaws

*Copy from `game/src/strike.rs`.*

A zone can follow a joint, so a blow lands where the animation shows it.

```rust
let sword = world.joint(knight, "sword")?;
let size = vec3(0.2, 0.2, 0.95);
let blade = Zone::on_joint(sword, Region::Box { size }).shifted(Vec3::Z * 0.56);
```

- `world.joint` finds a joint by its bone's name in Blender. `Light::on_joint` takes the
  same joint, and `world.joint_transform` tells where it is.
- The z axis of a joint runs along its bone.
- The zone does not notice the object it belongs to. Add `.noticing_solids()` to hit
  walls, the ground and other solid bodies.
- Add the zone when the blow gets dangerous and remove it afterwards.
- `object.play_once(swing)` plays a clip and keeps its last pose.
  `object.seconds_into(swing)` tells how far it has come.

## Models and levels

*Copy from `assets/`, where Python scripts build the demo's `.blend` files.*

`Model::load` and `Level::load` read `.blend`, `.glb` and `.gltf`. A `.blend` needs
Blender, which the engine finds through the `BLENDER` variable, then `PATH`, then the
newest install. The exported file stays in a cache until the `.blend` changes.

In Blender:

- Name each material after one the game adds. Endings like `.001` are ignored.
- Make models face -Y.
- Set colour with the material's base colour, vertex colours, an image texture, or all of
  them multiplied. A glyph shows the average colour of what it covers, so paint large
  shapes. Textures repeat, and are kept at 512x512. Transparency and Mapping nodes are
  ignored: scale the UVs to tile a texture. Equal pictures count once. One that the
  graphics card has no room for is drawn in its average colour.
- Actions become animation clips. A model has one skeleton at most.
- In a level, empties become markers: `level.marker("Player start")`. Their custom
  properties come along: `marker.properties.number("radius")`.

### Fill, add and remove a level

*Copy from `game/src/grounds.rs` and `game/src/place.rs`.*

You fill a `Level` with the same verbs as a `World`, on any thread. Then you add it whole
and remove it whole.

```rust
let mut level = Level::load("levels/yard.blend")?;
level.make_solid_except(&["water"])?;
level.add_swarm(level.roots_on("turf", 160.0, 1), grass);
let barrel = level.spawn("barrel", Object::actor(barrel_model.clone()).at(place));
level.add_body(barrel, &Body::Moving { shape: Shape::Hull, kilograms: 50.0 })?;

let yard = world.add_level(&level, Vec3::ZERO)?;
world.remove_level(yard);
```

- Put the slow work into filling: files, shapes and grass. Adding the demo's courtyard
  takes about half a millisecond.
- Objects take a `Model` here, where a world takes a `ModelId`. Clones of a `Model` or a
  `Level` share their meshes.
- A name that is taken gets a number: `barrel`, `barrel.001`.
- `level.ground_at("turf", spot)` gives the highest point there, to stand things on hills.
- `world.level(yard)` finds what is in a level by name, such as `object("barrel")`,
  `objects_named("barrel")`, `zone("Chapel")` and `marker("Exit")`.
- `world.add_to_level(yard, |world| ..)` is for what needs a world, such as a monster with
  joints. What the function adds goes away with the level.
- Add each material once, at the start. Levels share them by name, and an unknown one is an
  error before any of the level is added.
- Use `world.remove_model` for models that you added yourself.

### Go through a door

*Copy from `game/src/journey.rs` and `Demo::enter` in `game/src/demo.rs`.*

`Loading` fills the next level on another thread while the game goes on. It works for
anything slow.

```rust
self.next = Loading::start(|| dungeon());

// In each update:
if let Some(level) = self.next.take() {
    self.enter(world, &level?)?;
}
```

- `take` gives the result once, as soon as it is there. `wait` waits for it, and `is_busy`
  is for a loading screen.
- A panic in the function comes out of `take` or `wait`.
- Add the new level before you remove the old one, so the hero can stay if that fails.

A level that comes back is as it was made. To find it as the hero left it, keep its memory:

```rust
let memory = world.level(yard).map(|level| level.memory());
world.remove_level(yard);
// Later:
let yard = world.add_level(&level, Vec3::ZERO)?;
world.recall(yard, &memory.unwrap_or_default());
```

- A `LevelMemory` holds where the level's own objects are and which are gone. It leaves out
  speeds, animations and what `add_to_level` added.
- It can be saved with serde. It knows objects by name, so renaming one makes old saves
  forget it.

## Panels

*Copy from `game/src/hud.rs` and `game/src/sheet.rs`.*

`Game::ui` puts text over the world: health, menus, names over heads. It runs after every
update and describes all panels anew, so a panel goes away when the game stops adding it.

```rust
fn ui(&mut self, world: &mut World, ui: &mut Ui) {
    let panel = Panel::hud("health").fixed(Anchor::BottomLeft).shifted(2, -1);
    ui.panel(panel, |ui| {
        ui.stack(Stack::row().gap(1), |ui| {
            ui.text("HP");
            ui.meter(Meter::new(self.health).wide(20));
        });
    });
}
```

| Panel | Mouse and keyboard |
| --- | --- |
| `hud` | belong to the game, except on buttons |
| `window` | the mouse belongs to the window while it is over it. Can be dragged |
| `menu` | both belong to the menu. Arrow keys and Enter work its buttons |

The `Input` that `update` gets leaves out what belongs to a panel, so a click on a window
never swings a sword. `ui.input()` has everything, for keys that open and close panels.

| Choose | With |
| --- | --- |
| Place | `fixed` or `draggable` at an `Anchor`, `above` a point in the world |
| Background | `backdrop`: `Opaque`, `Dimmed(0.2)` or `Clear` |
| Line around it | `framed`: `Single`, `Double`, `Heavy`, `Ascii` or `None` |
| Size | `wide` and `high`, in cells. Without them a panel fits its contents |
| Size of the characters | `letters` |
| `[x]` and Escape | `closable`. `ui.panel(..).is_closed()` tells when it was used |

### Widgets

Everything in a panel takes up whole cells, one character to a cell.

- **Layout**: `row`, `column`, and `stack` for gaps, alignment and sizes. `space` pushes
  what follows to the far side and `leader('.')` fills the way there. `rule` draws a line
  that joins the frame. `scroll` holds more rows than fit.
- **Sizes**: `Length::Fit`, a number of cells, or `Length::Share(2)` of the room left.
- **Show**: `text`, `meter`, `portrait`, and `sketch` for characters set one by one.
- **Press**: `button`, `toggle`, and `pressable`, which makes anything a button. They
  return a `Touch` that knows `is_hovered`, `is_clicked` and how far it was `dragged`.
- **Explain**: `tip` adds a small panel beside the cursor.

Write your own widgets as functions that take `&mut Contents`. `Text::new("..")` sets an
ink and wraps. `ui.set_theme` changes the inks of everything else.

### Portraits

`ui.portrait(Portrait::of(knight).turned(0.5))` shows an object in 3D, as it is now and in
light of its own. For something that is not in the world, such as an item in a shop, spawn
it with `Object::actor(model).hidden()`.

## Without a window

```sh
cargo run --release -p game -- snapshot pond.png --at -6,-1.5 --walk 1,0.6
cargo run --release -p game -- snapshot dungeon.png --place dungeon
cargo run --release -p game -- benchmark --size 2560x1440
```

They use `Offscreen`, which plays a game and returns pictures, timings and glyph counts.
Use it in tests too, as `game/src/demo_tests.rs` does.
