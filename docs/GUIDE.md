# Guide

How to make things with the glyph crates. They are Bevy plugins, so a game is a Bevy
app. `demo/` uses all of it, and most sections name a file to copy from.

- [The world](#the-world)
- [Materials](#materials)
- [Swarms](#swarms)
- [Bursts](#bursts)
- [Fields](#fields)
- [Physics](#physics)
- [Models and levels](#models-and-levels)
- [Panels](#panels)
- [Without a window](#without-a-window)

| Crate | Holds |
| --- | --- |
| `glyphs` | `GlyphPlugin`: draws the world as text. Materials, swarms, bursts, fields, models, levels |
| `glyphs_ui` | `GlyphUiPlugin`: panels of text over the world |
| `glyphs_physics` | `GlyphPhysicsPlugin`: bodies, characters, water and zones, on `bevy_rapier3d` |

Each has a `prelude` but `glyphs_physics`, which has few names.

## The world

*Copy from `glyphs/examples/hello.rs`, the smallest app.*

```rust
let gpu = GlyphGpu::request()?;
let plugins = DefaultPlugins
    .set(gpu.render_plugin())
    // It would show each frame one frame later.
    .disable::<PipelinedRenderingPlugin>();
App::new().add_plugins((plugins, GlyphPlugin::new(&gpu)?));
```

Move things in `FixedUpdate`. The renderer draws as often as it can and glides between
those updates. Set `PreviousTransform` or `PreviousCamera` to `None` to move something
at once.

1 unit is 1 metre and z is up, so do not use Bevy's `looking_at` and `forward`. The
camera is an entity with a `GlyphCamera`, which has a `focus`, `yaw`, `pitch` and
`projection`. It looks down at an angle without perspective.

What has a `GridRole` is drawn, and so are its children:

- `GridRole::Scenery` stays put. All scenery shares one character grid, so pieces line
  up.
- `GridRole::Actor` moves, and carries its own grid along. A `GlyphModel` is one unless
  you say otherwise.

A `GlyphLight` shines from its entity. `Sky` is a resource with the sun and the light of
the sky, and `Wind` one with a `direction`, `strength`, `gusts`, `volatility` and
`gust_size`. Change them at any time. Press G in the demo to try the wind.

## Materials

*Copy from `demo/src/materials.rs` and `demo/shaders/materials/`.*

A material is a struct of settings and a WGSL file. `#[derive(Settings)]` writes the
matching WGSL struct, so the shader reads `settings.size` with no binding code.

```rust
#[derive(Settings)]
struct Scales {
    size: f32,
}

impl Material for Scales {
    const SHADER: GlyphShader = shader!("shaders/materials/scales.wgsl");

    fn look(&self) -> Look {
        Look::new(CellSize::Small).outlined(Outline::Silhouette)
    }
}
```

`app.add_glyph_material("scales", Scales { size: 0.3 })` then draws everything that
Blender calls `scales`. Put a `GlyphMaterial("scales".into())` beside a `Mesh3d` of your
own. A part whose material is unknown is not drawn, and the log says so.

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
`glyphs/src/render/shaders/surface_glyphs.wgsl`.

Glyphs have that size at every zoom. Zoomed out, things are made of fewer glyphs, so
limit how far a player can zoom out.

In WGSL, `'#'` is a character and `" .:-=+*#"` is a ramp from dark to bright, at most 24
characters long. These helpers cover most needs:

- **Characters**: `shaded(ramp, surface)`, `lit(character, surface)`, `pick(ramp,
  share)`, `glyph_of(character, colour)`, `no_glyph()`
- **Lines on a surface**: `is_on_line`, `line_character`
- **Light**: `light_at`, `openness`, and `trace`, which finds what a ray hits on screen
- **Motion and chance**: `wind_at`, `field`, `field_slope`, `noise`, `cloudy_noise`,
  `random`

A shader that does not compile is an error that names its file. Debug builds reload a
material's shader when you save it.

## Swarms

*Copy from `demo/src/swarms.rs`.*

A swarm is many free glyphs: grass, rain, fireflies. Scatter `Root`s through a box with
`Root::in_box`, or over a level with `Faces::roots_on`. Then write a `SwarmRule` whose
shader has `place(root, settings)` and `glyph(mote, settings)`, and give both to
`Swarms::add`. The position comes from the root, its seed and the time, so a swarm costs
the CPU nothing per frame.

Spawn a `GlyphSwarm(id)` to tie the swarm to an entity, such as one below a level. It is
removed with the entity.

Glyphs that overlap shine through each other. Set a glyph's `solid` to make it hide what
is behind it. `is_covered(root)` tells whether something thin lies over a root, such as
a path over grass.

## Bursts

*Copy from `demo/src/bursts.rs`.*

A burst is a puff of free glyphs that fly off when something happens: a splash, dust,
sparks. Write a `BurstRule`, add it once, then set it off as often as you like.

```rust
let sparks = bursts.add(Sparks { glow: 1.5 });
let shower = Burst { position, velocity: Vec3::Z * 1.5, spread: 4.5, count: 40 };
bursts.set_off(sparks, shower);
```

- `bursts` is the resource `Bursts`.
- The shader has `place(particle, settings)` and `glyph(mote, settings)`.
- A particle knows its `origin`, its own `velocity`, its `age` in seconds and the
  `share` of its life that is over.
- `thrown(particle, gravity, drag)` tells where it has fallen to.
- 256 bursts of one kind can fly at once. After that the oldest one ends early.

Any shader can set a glyph's `scale`, from 0.25 to 3.4. Use it for things that shrink or
grow, and leave it alone on surfaces, where the grid should stay even.

## Fields

*Copy from `demo/src/fields.rs`.*

A field is a 2D simulation over a patch of ground: ripples, trampled grass, footprints.
A `FieldRule`'s shader has one function, `step(at, here, settings)`. `Fields::add` takes
an `Area` and a rule. Games stir a field with `Fields::stamp`, and materials read it
through a `FieldId` in their settings. There is room for 16.

## Physics

*Copy from `demo/src/props.rs` and `demo/src/hero.rs`.*

`glyphs_physics` sets `bevy_rapier3d` up for a world with z up and adds what it lacks.
All of Rapier is there too, as `glyphs_physics::bevy_rapier3d`.

```rust
commands.entity(wall).insert(Body::Solid { passable: &["foliage"] });
commands.entity(chest).insert(Body::Moving { shape: Shape::Hull, kilograms: 18.0 });
commands.entity(knight).insert(Character { radius: 0.3, height: 1.8 });
```

| Component | Does |
| --- | --- |
| `Body::Solid` | has the exact triangles of its meshes, and follows its `Transform` |
| `Body::Moving` | falls, tumbles and can be pushed |
| `Character` | goes where its `Walk` takes it, climbs steps up to 0.4 m, shoves things |

Physics steps before `FixedUpdate` and characters walk after it, so game systems in
`FixedUpdate` need no order of their own. What has to see where a character ended up
runs in `FixedPostUpdate`, after `PhysicsSystems::Walk`.

- `walk.velocity` stays until you change it. `walk.jump(1.0)` launches the feet one
  metre up, only from the ground. `walk.footing()` tells what the character stands on.
- Push a body with Rapier's `ExternalImpulse`. Give it a `Velocity` to read how fast it
  goes.
- Cast rays with Rapier's `ReadRapierContext`. They find a new body after the next step.
- A body keeps the shape it was given, so an animated model collides in its rest pose.
- Characters may be children of a level that is moved, but not of one turned or scaled.

### Water

*Copy from `demo/src/pond.rs`.*

Spawn a `Water { size, swell }` at the middle of its surface, and moving bodies float.
The weight of a body against its size decides how deep it lies, at 1000 kilograms to a
cubic metre of water, and what is heavier sinks. `swell` is how far slow waves lift
things, in metres. `Buoyant::submerged` tells the share of a body that is under water.
Use it to stir ripples, as the demo's crates do.

Water has no looks of its own. Draw a surface at the same level.

### Zones

*Copy from `demo/src/journey/chapel.rs`.*

A zone is a box or a ball that stops nothing and notices the characters and moving
bodies in it.

```rust
let size = vec3(4.0, 4.0, 3.0);
commands.spawn((Zone::new(Region::Box { size }), Transform::from_translation(middle)));
```

- Read `Crossing` messages for what went `Way::In` or `Way::Out`.
- `Inside`, beside the zone, has what is in it now.

To place one in Blender, add an empty with a `radius`, or with a `size` of three
numbers, and pass its marker's `extras` to `Zone::from_extras`.

### Swords and jaws

*Copy from `demo/src/strike.rs`.*

A child of a joint moves with it, so a blow lands where the animation shows it.

```rust
let sword = joints.find(knight, "sword")?;
let blade = Zone::new(Region::Box { size: vec3(0.2, 0.95, 0.2) });
commands.spawn((blade, Transform::from_xyz(0.0, 0.56, 0.0), ChildOf(sword)));
```

- `Joints` is a system parameter. It finds a joint by its bone's name in Blender, once
  the model has spawned. Lights and things to hold can be children of a joint too.
- The y axis of a joint runs along its bone.
- The zone does not notice what it is a child of. Add `.noticing_solids()` to hit walls,
  the ground and other solid bodies.
- Spawn the zone when the blow gets dangerous and despawn it afterwards.
- `demo/src/moves.rs` plays clips by name and tells how far one has come.

## Models and levels

*Copy from `assets/`, where Python scripts build the demo's `.blend` files.*

Bevy's asset server loads `.blend`, `.glb` and `.gltf`, in the background. A `.blend`
needs Blender, which the loader finds through the `BLENDER` variable, then `PATH`, then
the newest install. The exported file stays in `target/asset_cache` until the `.blend`
changes. A `.glb` from elsewhere usually has y up, so turn it.

```rust
commands.spawn(GlyphModel(assets.load("models/dragon.blend")));
```

In Blender:

- Name each material after one the game adds. Endings like `.001` are ignored.
- Make models face -Y.
- Set colour with the material's base colour, vertex colours, an image texture, or all
  of them multiplied. A glyph shows the average colour of what it covers, so paint large
  shapes. Textures repeat. Equal pictures count once. One that the graphics card has no
  room for is drawn in its average colour.
- Actions become animation clips, which Bevy plays.
- In a level, empties become markers, and their custom properties come along.

### Fill a level

*Copy from `demo/src/journey/builder.rs` and `demo/src/journey/courtyard.rs`.*

`GlyphLevel` draws a file as a level: one root, with each object of the file as a thing
of its own below it. When all of it is there, it triggers `LevelReady`. Add the rest in
an observer, as children of the level.

```rust
fn furnish(
    ready: On<LevelReady>,
    markers: Markers,
    faces: Faces,
    mut swarms: ResMut<Swarms>,
    mut commands: Commands,
) {
    let level = ready.entity;
    let roots = faces.roots_on(level, "turf", 160.0, 1);
    let grass = GlyphSwarm(swarms.add(roots, Grass { height: 0.24 }));
    commands.spawn((grass, ChildOf(level)));
    for lamp in markers.starting_with(level, "Lamp") {
        commands.entity(lamp.entity).insert(GlyphLight::default());
    }
}
```

- `Markers::find` finds a marker by its name. Insert on its `entity`, or spawn below it.
- `Faces::roots_on` spreads roots over every face with a material.
- `commands.entity(level).despawn()` removes the level and everything below it.
- Add materials once, at the start. Levels share them by name.

### Go through a door

*Copy from `demo/src/journey/mod.rs`.*

Load the next level while the game goes on, spawn it once
`AssetServer::is_loaded_with_dependencies` says so, and despawn the old one in the new
one's `LevelReady`. Then the hero can stay if something fails.

A level that comes back is as it was made. To find it as the hero left it, keep its
memory:

- Give each thing that matters a `Name` of its own and a `Remembered`.
- Clone the `LevelMemory` that sits beside the `GlyphLevel` before you despawn the
  level.
- Spawn the level with that memory the next time.

A `LevelMemory` holds where those things are and which are gone. It leaves out speeds
and animations. It can be saved with serde. It knows things by name, so renaming one
makes old saves forget it.

## Panels

*Copy from `demo/src/hud.rs` and `demo/src/sheet.rs`.*

Panels put text over the world: health, menus, names over heads. A system in `Update`
takes `Ui` and describes them anew in every frame, so a panel goes away when no system
adds it.

```rust
fn show_health(health: Single<&Health, With<Hero>>, mut ui: Ui) {
    let panel = Panel::hud("health").fixed(Anchor::BottomLeft).shifted(2, -1);
    ui.panel(panel, |ui| {
        ui.stack(Stack::row().gap(1), |ui| {
            ui.text("HP");
            ui.meter(Meter::new(health.0).wide(20));
        });
    });
}
```

| Panel | Mouse and keyboard |
| --- | --- |
| `hud` | belong to the game, except on buttons |
| `window` | the mouse belongs to the window while it is over it. Can be dragged |
| `menu` | both belong to the menu. Arrow keys and Enter work its buttons |

Bevy's `ButtonInput` leaves out what belongs to a panel, so a click on a window never
swings a sword. `ui.input()` has everything, for keys that open and close panels.
`GameCursor` is the cursor without panels. `MessageReader<KeyboardInput>` and its like
still see it all.

| Choose | With |
| --- | --- |
| Place | `fixed` or `draggable` at an `Anchor`, `above` a point in the world |
| Background | `backdrop`: `Opaque`, `Dimmed(0.2)` or `Clear` |
| Line around it | `framed`: `Single`, `Double`, `Heavy`, `Ascii` or `None` |
| Size | `wide` and `high`, in cells. Without them a panel fits its contents |
| Size of the characters | `letters` |
| `[x]` and Escape | `closable`. `ui.panel(..).is_closed()` tells when it was used |

When one character changes, the text of all panels is uploaded again. A HUD does not
notice, but a screen full of text takes 2 ms.

### Widgets

Everything in a panel takes up whole cells, one character to a cell.

- **Layout**: `row`, `column`, and `stack` for gaps, alignment and sizes. `space` pushes
  what follows to the far side and `leader('.')` fills the way there. `rule` draws a
  line that joins the frame. `scroll` holds more rows than fit.
- **Sizes**: `Length::Fit`, a number of cells, or `Length::Share(2)` of the room left.
- **Show**: `text`, `meter`, `portrait`, and `sketch` for characters set one by one.
- **Press**: `button`, `toggle`, and `pressable`, which makes anything a button. They
  return a `Touch` that knows `is_hovered`, `is_clicked` and how far it was `dragged`.
- **Explain**: `tip` adds a small panel beside the cursor.

Write your own widgets as functions that take `&mut Contents`. `Text::new("..")` sets an
ink and wraps. `ui.set_theme` changes the inks of everything else.

### Portraits

`ui.portrait(Portrait::of(knight).turned(0.5))` shows a thing in 3D, as it is now and in
light of its own. For something that is not in the world, such as an item in a shop,
spawn it with `Visibility::Hidden`.

## Without a window

```sh
cargo run --release -p demo -- snapshot pond.png --at -6,-1.5 --walk 1,0.6
cargo run --release -p demo -- snapshot dungeon.png --place dungeon
cargo run --release -p demo -- benchmark --size 2560x1440
```

They use `Offscreen`, which plays an app and returns pictures, timings and glyph counts.
Use it in tests too, as `demo/src/demo_tests.rs` does.
