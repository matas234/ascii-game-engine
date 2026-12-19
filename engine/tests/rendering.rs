//! Draws small worlds without a window and looks at the pixels. Needs a graphics card.

#[path = "rendering/levels.rs"]
mod levels;

use std::error::Error;
use std::sync::Arc;

use engine::asset::{Model, ModelError, Part, Texture, Vertex};
use engine::image::{Rgba, RgbaImage};
use engine::offscreen::{Offscreen, OffscreenError};
use engine::prelude::*;
use engine::scene::Sky;

type TestResult = Result<(), Box<dyn Error + Send + Sync>>;

const SIZE: [u32; 2] = [480, 320];
const PIXELS_PER_METRE: f32 = 64.0;

struct Still;

impl Game for Still {
    fn update(&mut self, _: &mut World, _: &Input, _: &Tick) {}
}

#[derive(Settings)]
struct Checks {
    side: f32,
}

impl Material for Checks {
    const SHADER: Shader = shader!("tests/shaders/checks.wgsl");

    fn look(&self) -> Look {
        Look::default().outlined(Outline::Creases)
    }
}

#[derive(Settings)]
struct Spark {
    colour: Vec3,
}

impl SwarmRule for Spark {
    const SHADER: Shader = shader!("tests/shaders/spark.wgsl");
}

#[derive(Settings)]
struct Scaled {
    scale: f32,
}

impl SwarmRule for Scaled {
    const SHADER: Shader = shader!("tests/shaders/scaled.wgsl");
}

#[derive(Settings)]
struct Leaf {
    give: f32,
}

impl SwarmRule for Leaf {
    const SHADER: Shader = shader!("tests/shaders/leaf.wgsl");
}

/// Stands a little in front of its root.
#[derive(Settings)]
struct Cover {
    solid: u32,
}

impl SwarmRule for Cover {
    const SHADER: Shader = shader!("tests/shaders/cover.wgsl");
}

#[derive(Settings)]
struct Puff;

impl BurstRule for Puff {
    const SHADER: Shader = shader!("tests/shaders/puff.wgsl");

    fn seconds(&self) -> f32 {
        0.5
    }
}

#[derive(Settings)]
struct Broken;

impl Material for Broken {
    const SHADER: Shader = shader!("tests/shaders/broken.wgsl");
}

fn face(corner: Vec3, across: Vec3, up: Vec3) -> ([Vertex; 4], [u32; 6]) {
    let vertex = |u: f32, v: f32| Vertex {
        position: corner + across * u + up * v,
        normal: across.cross(up).normalize(),
        uv: vec2(u * across.length(), v * up.length()),
        colour: Vec3::splat(0.8),
        ..Vertex::default()
    };
    let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    (corners.map(|(u, v)| vertex(u, v)), [0, 1, 2, 0, 2, 3])
}

/// The top and the two sides of a box that face the camera.
fn block(size: Vec3) -> Result<Model, ModelError> {
    let (x, y, z) = (Vec3::X * size.x, Vec3::Y * size.y, Vec3::Z * size.z);
    let corner = -(x + y) / 2.0;
    let faces = [
        face(corner + z, x, y),
        face(corner, x, z),
        face(corner + y, -y, z),
    ];
    let vertices = faces.iter().flat_map(|(corners, _)| *corners).collect();
    let indices = (0..)
        .zip(&faces)
        .flat_map(|(number, (_, corners))| corners.map(|index| index + number * 4))
        .collect();
    let part = Part {
        material: "checks".to_owned(),
        texture: None,
        vertices,
        indices,
    };
    Model::new(vec![part], None)
}

fn fill(world: &mut World) -> TestResult {
    world.materials.add("checks", Checks { side: 0.5 });
    world.sky = Sky {
        ambient: Vec3::splat(0.5),
        ..Sky::default()
    };
    let floor = world.add_model(block(vec3(30.0, 30.0, 0.5))?)?;
    let crate_model = world.add_model(block(vec3(1.0, 1.3, 1.6))?)?;
    world.spawn(Object::scenery(floor).at(vec3(0.0, 0.0, -0.5)));
    world.spawn(Object::scenery(crate_model).at(vec3(-1.1, 0.6, 0.0)));
    world.spawn(Object::actor(crate_model).at(vec3(1.0, -0.4, 0.0)));
    Ok(())
}

fn stage() -> Result<Offscreen<Still>, OffscreenError> {
    Offscreen::new(SIZE, |world| {
        fill(world)?;
        Ok(Still)
    })
}

fn picture<G: Game>(stage: &mut Offscreen<G>) -> Result<RgbaImage, OffscreenError> {
    stage.draw(1.0)?;
    stage.picture()
}

fn is_lit(pixel: &Rgba<u8>) -> bool {
    pixel.0[..3].iter().any(|&channel| channel > 24)
}

/// Pixels that differ between a picture and one whose content moved by `shift`.
fn differing(before: &RgbaImage, after: &RgbaImage, shift: [i32; 2]) -> usize {
    let moved = |x: u32, y: u32| {
        let x = x.checked_add_signed(shift[0])?;
        let y = y.checked_add_signed(shift[1])?;
        after.get_pixel_checked(x, y)
    };
    before
        .enumerate_pixels()
        .filter_map(|(x, y, pixel)| moved(x, y).map(|other| (pixel, other)))
        .filter(|(pixel, other)| {
            // Rounding may move a colour by one step.
            let channels = pixel.0.iter().zip(&other.0);
            channels.into_iter().any(|(a, b)| a.abs_diff(*b) > 1)
        })
        .count()
}

fn pan(stage: &mut Offscreen<Still>, right: f32, up: f32) {
    let axes = stage.world.camera.axes();
    let zoom = stage.world.camera.view(SIZE).pixels_per_metre;
    let metres = (axes.right * right + axes.up * up) / zoom;
    stage.world.camera.focus += metres;
}

#[test]
fn glyphs_do_not_shimmer_when_the_camera_moves() -> TestResult {
    let mut stage = stage()?;
    let before = picture(&mut stage)?;
    assert!(before.pixels().filter(|pixel| is_lit(pixel)).count() > 10_000);
    pan(&mut stage, 23.0, 11.0);
    let after = picture(&mut stage)?;
    assert_eq!(differing(&before, &after, [-23, 11]), 0);
    Ok(())
}

#[test]
fn the_camera_glides_between_two_updates_unless_it_teleports() -> TestResult {
    let mut stage = stage()?;
    let before = picture(&mut stage)?;
    stage.update(&Input::default());
    pan(&mut stage, 8.0, 0.0);
    for (between, moved) in [(0.0, 0), (0.25, -2), (0.5, -4), (1.0, -8)] {
        stage.draw(between)?;
        let changed = differing(&before, &stage.picture()?, [moved, 0]);
        assert_eq!(changed, 0, "{between} of the way");
    }
    let there = stage.world.camera;
    stage.world.teleport_camera(there);
    stage.draw(0.0)?;
    assert_eq!(differing(&before, &stage.picture()?, [-8, 0]), 0);
    Ok(())
}

fn zoom<G>(stage: &mut Offscreen<G>, pixels_per_metre: f32) {
    stage.world.camera.projection = Projection::Orthographic { pixels_per_metre };
}

#[test]
fn magnified_glyphs_do_not_shimmer_either() -> TestResult {
    let mut stage = stage()?;
    for pixels_per_metre in [30.0, 53.0, 110.0] {
        zoom(&mut stage, pixels_per_metre);
        let before = picture(&mut stage)?;
        pan(&mut stage, 23.0, 11.0);
        let changed = differing(&before, &picture(&mut stage)?, [-23, 11]);
        assert_eq!(changed, 0, "{pixels_per_metre} pixels to a metre");
    }
    Ok(())
}

#[test]
fn zooming_keeps_the_same_glyphs() -> TestResult {
    let mut stage = stage()?;
    let mut counts_at = |pixels_per_metre| {
        zoom(&mut stage, pixels_per_metre);
        stage.draw(1.0)?;
        let counts = stage.counts()?;
        Ok::<_, OffscreenError>((counts.anchors, counts.glyphs))
    };
    let usual = counts_at(PIXELS_PER_METRE)?;
    for pixels_per_metre in [48.0, 75.0, 160.0] {
        assert_eq!(counts_at(pixels_per_metre)?, usual);
    }
    Ok(())
}

#[test]
fn moving_less_than_half_a_pixel_changes_nothing() -> TestResult {
    let mut stage = stage()?;
    let before = picture(&mut stage)?;
    pan(&mut stage, 0.4, -0.4);
    assert_eq!(differing(&before, &picture(&mut stage)?, [0, 0]), 0);
    Ok(())
}

#[test]
fn an_actor_carries_its_glyphs_along() -> TestResult {
    let mut spawned = None;
    let mut stage = Offscreen::new(SIZE, |world| {
        world.materials.add("checks", Checks { side: 0.5 });
        world.sky.sun_colour = Vec3::ZERO;
        world.sky.ambient = Vec3::splat(0.5);
        let model = world.add_model(block(vec3(1.0, 1.3, 1.6))?)?;
        spawned = Some(world.spawn(Object::actor(model)));
        Ok(Still)
    })?;
    let before = picture(&mut stage)?;
    assert!(before.pixels().any(is_lit));
    let step = stage.world.camera.axes().right * 7.0 / PIXELS_PER_METRE;
    let actor = stage.world.object_mut(spawned.unwrap()).unwrap();
    actor.teleport(Transform {
        position: step,
        ..actor.transform
    });
    assert_eq!(differing(&before, &picture(&mut stage)?, [7, 0]), 0);
    Ok(())
}

#[test]
fn only_glyphs_reach_the_screen() -> TestResult {
    let mut stage = stage()?;
    let shown = picture(&mut stage)?;
    let black = shown.pixels().filter(|pixel| !is_lit(pixel)).count();
    let share = black as f32 / (SIZE[0] * SIZE[1]) as f32;
    assert!(share > 0.5, "only {share} of the picture is black");
    Ok(())
}

#[test]
fn a_swarm_hides_behind_things() -> TestResult {
    let count = |height: f32| -> Result<usize, OffscreenError> {
        let mut stage = Offscreen::new(SIZE, |world| {
            fill(world)?;
            let low = vec3(-1.0, -1.0, height);
            let roots = Root::in_box(low, low + vec3(2.0, 2.0, 0.1), 500, 3);
            world.swarms.add(roots, Spark { colour: Vec3::X });
            Ok(Still)
        })?;
        let shown = picture(&mut stage)?;
        let is_red = |pixel: &&Rgba<u8>| pixel.0[0] > 60 && pixel.0[1] < 20;
        Ok(shown.pixels().filter(is_red).count())
    };
    assert!(count(1.8)? > 500);
    assert_eq!(count(-2.0)?, 0);
    Ok(())
}

/// The mean red, green and blue around a point 80 pixels from the middle both ways.
fn quarter(picture: &RgbaImage, right: bool, low: bool) -> [f32; 3] {
    let corner = |end: bool, side: u32| side / 2 - 104 + if end { 160 } else { 0 };
    let (left, top) = (corner(right, SIZE[0]), corner(low, SIZE[1]));
    let pixels =
        (0..48 * 48).map(|at| picture.get_pixel(left + at % 48, top + at / 48));
    let totals = pixels.fold([0.0; 3], |sum: [f32; 3], pixel| {
        [0, 1, 2].map(|channel| sum[channel] + f32::from(pixel.0[channel]))
    });
    totals.map(|total| total / (48.0 * 48.0))
}

#[test]
fn a_texture_colours_glyphs_the_right_way_up() -> TestResult {
    const RED: [u8; 3] = [255, 0, 0];
    const GREEN: [u8; 3] = [0, 255, 0];
    const BLUE: [u8; 3] = [0, 0, 255];
    const WHITE: [u8; 3] = [255; 3];
    let texture = Arc::new(Texture::new([2, 2], vec![RED, GREEN, BLUE, WHITE])?);
    let mut stage = Offscreen::new(SIZE, |world| {
        world.materials.add("checks", Checks { side: 100.0 });
        world.sky.ambient = Vec3::splat(2.0);
        let axes = world.camera.axes();
        let side = 5.0;
        let corner = -(axes.right + axes.up) * side / 2.0;
        let (corners, indices) = face(corner, axes.right * side, axes.up * side);
        let vertices = corners.map(|vertex| Vertex {
            uv: vertex.uv / side,
            ..vertex
        });
        let part = Part {
            material: "checks".to_owned(),
            texture: Some(texture),
            vertices: vertices.to_vec(),
            indices: indices.to_vec(),
        };
        let sign = world.add_model(Model::new(vec![part], None)?)?;
        world.spawn(Object::scenery(sign));
        Ok(Still)
    })?;
    let picture = picture(&mut stage)?;
    let [red, green, blue] = quarter(&picture, false, false);
    assert!(
        red > 2.0 * green.max(blue),
        "top left: {red} {green} {blue}"
    );
    let [red, green, blue] = quarter(&picture, true, false);
    assert!(
        green > 2.0 * red.max(blue),
        "top right: {red} {green} {blue}"
    );
    let [red, green, blue] = quarter(&picture, false, true);
    assert!(
        blue > 2.0 * red.max(green),
        "bottom left: {red} {green} {blue}"
    );
    let [red, green, blue] = quarter(&picture, true, true);
    assert!(
        red.min(green).min(blue) > 5.0,
        "bottom right: {red} {green} {blue}"
    );
    Ok(())
}

/// The width and height of everything lit.
fn lit_size(picture: &RgbaImage) -> [u32; 2] {
    let lit = || {
        picture
            .enumerate_pixels()
            .filter(|(.., pixel)| is_lit(pixel))
    };
    let length = |along: fn((u32, u32)) -> u32| {
        let places = || lit().map(|(x, y, _)| along((x, y)));
        let first = places().min().unwrap_or(0);
        places().max().map_or(0, |last| last - first + 1)
    };
    [length(|(x, _)| x), length(|(_, y)| y)]
}

#[test]
fn a_glyph_can_set_its_scale() -> TestResult {
    let drawn = |scale: f32| -> Result<[u32; 2], OffscreenError> {
        let mut stage = Offscreen::new(SIZE, |world| {
            let roots = Root::in_box(Vec3::ZERO, Vec3::ZERO, 1, 1);
            world.swarms.add(roots, Scaled { scale });
            Ok(Still)
        })?;
        Ok(lit_size(&picture(&mut stage)?))
    };
    let [usual, half, double] = [drawn(1.0)?, drawn(0.5)?, drawn(2.0)?];
    let is_near = |side: u32, wanted: f32| (side as f32 - wanted).abs() <= 2.5;
    let check = |sides: [u32; 2], scale: f32| {
        let pairs = sides.into_iter().zip(usual);
        pairs
            .into_iter()
            .all(|(side, usual)| is_near(side, usual as f32 * scale))
    };
    assert!(check(half, 0.5), "{half:?} from {usual:?}");
    assert!(check(double, 2.0), "{double:?} from {usual:?}");
    assert_eq!(drawn(0.0)?, [0, 0]);
    Ok(())
}

#[test]
fn only_solid_glyphs_hide_what_is_behind_them() -> TestResult {
    let red_pixels = |solid: u32| -> Result<usize, OffscreenError> {
        let mut stage = Offscreen::new(SIZE, |world| {
            let roots = Root::in_box(Vec3::ZERO, Vec3::ZERO, 1, 1);
            world.swarms.add(roots.clone(), Spark { colour: Vec3::X });
            world.swarms.add(roots, Cover { solid });
            Ok(Still)
        })?;
        let shown = picture(&mut stage)?;
        assert!(shown.pixels().any(|pixel| pixel.0[1] > 60));
        Ok(shown.pixels().filter(|pixel| pixel.0[0] > 60).count())
    };
    assert!(red_pixels(0)? > 5);
    assert_eq!(red_pixels(1)?, 0);
    Ok(())
}

#[test]
fn an_even_wind_blows_as_far_as_it_is_strong() -> TestResult {
    let leftmost = |strength: f32| -> Result<u32, Box<dyn Error + Send + Sync>> {
        let mut stage = Offscreen::new(SIZE, |world| {
            let right = world.camera.axes().right;
            world.wind = Wind {
                direction: right.y.atan2(right.x),
                strength,
                gusts: 0.0,
                volatility: 0.0,
                ..Wind::default()
            };
            let roots = Root::in_box(Vec3::ZERO, Vec3::ZERO, 1, 1);
            world.swarms.add(roots, Leaf { give: 0.1 });
            Ok(Still)
        })?;
        let shown = picture(&mut stage)?;
        let lit = shown.enumerate_pixels().filter(|(.., pixel)| is_lit(pixel));
        Ok(lit.map(|(x, ..)| x).min().ok_or("nothing is lit")?)
    };
    let moved = leftmost(5.0)?.abs_diff(leftmost(0.0)?);
    // 5 m/s times 0.1 is half a metre, at 64 pixels to a metre.
    assert!(moved.abs_diff(32) <= 1, "{moved}");
    Ok(())
}

#[test]
fn a_burst_flies_apart_falls_and_ends() -> TestResult {
    let mut stage = Offscreen::new(SIZE, |world| {
        let puff = world.bursts.add(Puff);
        let burst = Burst {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            spread: 2.0,
            count: 100,
        };
        world.bursts.set_off(puff, burst);
        Ok(Still)
    })?;
    let wait = |stage: &mut Offscreen<Still>, updates: usize| {
        (0..updates).for_each(|_| stage.update(&Input::default()));
    };
    wait(&mut stage, 6);
    let early = lit_size(&picture(&mut stage)?);
    wait(&mut stage, 18);
    let late = lit_size(&picture(&mut stage)?);
    assert!(
        early[0] > 10 && late[0] > early[0] * 2,
        "{early:?} {late:?}"
    );
    wait(&mut stage, 12);
    assert_eq!(lit_size(&picture(&mut stage)?), [0, 0]);
    Ok(())
}

#[test]
fn a_broken_shader_is_an_error_that_names_its_file() -> TestResult {
    let mut stage = stage()?;
    stage.world.materials.add("broken", Broken);
    let error = stage.draw(1.0).unwrap_err();
    assert!(matches!(error, OffscreenError::Render(_)));
    let message = error.to_string();
    assert!(message.contains("broken.wgsl"), "{message}");
    assert!(message.contains("missing_function"), "{message}");
    Ok(())
}

/// Changed pixels for each lit one, from frame to frame while the camera moves.
fn restlessness(
    stage: &mut Offscreen<Still>,
    step: fn(&mut Camera),
) -> Result<f32, OffscreenError> {
    const FRAMES: usize = 6;
    let pictures = (0..FRAMES)
        .map(|_| {
            step(&mut stage.world.camera);
            picture(stage)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let changes = pictures.windows(2).map(|pair| {
        let lit = pair[0].pixels().filter(|pixel| is_lit(pixel)).count();
        differing(&pair[0], &pair[1], [0, 0]) as f32 / lit as f32
    });
    Ok(changes.sum::<f32>() / (FRAMES - 1) as f32)
}

/// Looks at the floor 14 metres from the world's origin.
fn far_stage() -> Result<Offscreen<Still>, OffscreenError> {
    let mut stage = stage()?;
    stage.world.camera.focus = vec3(10.0, 10.0, 0.0);
    Ok(stage)
}

#[test]
fn glyphs_stay_in_place_while_the_camera_turns() -> TestResult {
    let changed = restlessness(&mut far_stage()?, |camera| camera.yaw += 0.002)?;
    assert!(changed < 0.25, "{changed}");
    Ok(())
}

/// The test world with a panel over it.
struct Paneled {
    panel: Panel,
    portrait: Option<Portrait>,
}

impl Game for Paneled {
    fn update(&mut self, _: &mut World, _: &Input, _: &Tick) {}

    fn ui(&mut self, _: &mut World, ui: &mut Ui) {
        ui.panel(self.panel.clone(), |ui| {
            if let Some(portrait) = self.portrait {
                ui.portrait(portrait);
            }
        });
    }
}

/// In the corner, 200 by 160 pixels.
fn corner_panel(backdrop: Backdrop) -> Panel {
    Panel::hud("corner").wide(20).high(10).backdrop(backdrop)
}

fn paneled(panel: Panel) -> Result<Offscreen<Paneled>, OffscreenError> {
    let portrait = None;
    let mut stage = Offscreen::new(SIZE, |world| {
        fill(world)?;
        Ok(Paneled { panel, portrait })
    })?;
    stage.update(&Input::default());
    stage.draw(1.0)?;
    Ok(stage)
}

/// How many pixels have ink in them, left and right of the panel's edge.
fn lit_beside(picture: &RgbaImage) -> [usize; 2] {
    let lit = picture
        .enumerate_pixels()
        .filter(|(.., pixel)| is_lit(pixel));
    let is_behind = |x: u32, y: u32| x < 200 && y < 160;
    let (behind, beside): (Vec<_>, Vec<_>) =
        lit.partition(|(x, y, _)| is_behind(*x, *y));
    [behind.len(), beside.len()]
}

#[test]
fn a_panel_hides_or_dims_only_what_is_behind_it() -> TestResult {
    let lit = |backdrop| -> Result<[usize; 2], OffscreenError> {
        Ok(lit_beside(&paneled(corner_panel(backdrop))?.picture()?))
    };
    let [clear, beside] = lit(Backdrop::Clear)?;
    assert!(clear > 1000, "{clear}");
    assert_eq!(lit(Backdrop::Opaque)?, [0, beside]);
    let [dimmed, still_beside] = lit(Backdrop::Dimmed(0.1))?;
    assert!(dimmed > 0 && dimmed < clear, "{dimmed} of {clear}");
    assert_eq!(still_beside, beside);
    Ok(())
}

fn with_portrait() -> Result<(Offscreen<Paneled>, ObjectId), OffscreenError> {
    let mut stage = paneled(corner_panel(Backdrop::Opaque))?;
    let model = block(vec3(1.0, 1.3, 1.6))
        .map_err(|error| OffscreenError::Start(Box::new(error)))?;
    let model = stage.world.add_model(model);
    let model = model.map_err(|error| OffscreenError::Start(Box::new(error)))?;
    let object = stage.world.spawn(Object::actor(model).hidden());
    let portrait = Portrait::of(object).turned(-0.7).from_above(0.6);
    stage.game.portrait = Some(portrait);
    stage.update(&Input::default());
    stage.draw(1.0)?;
    Ok((stage, object))
}

#[test]
fn a_portrait_shows_an_object_that_the_world_does_not() -> TestResult {
    let (mut stage, object) = with_portrait()?;
    assert!(lit_beside(&stage.picture()?)[0] > 1000);
    assert!(stage.counts()?.portrait_glyphs > 50);
    stage.world.despawn(object);
    stage.draw(1.0)?;
    assert_eq!(lit_beside(&stage.picture()?)[0], 0);
    Ok(())
}

/// Pixels where ink came or went. Shades of the same ink do not count.
fn redrawn(before: &RgbaImage, after: &RgbaImage) -> usize {
    let pairs = before.pixels().zip(after.pixels());
    let differ = |(a, b): &(&Rgba<u8>, &Rgba<u8>)| {
        a.0.iter().zip(&b.0).any(|(a, b)| a.abs_diff(*b) > 24)
    };
    pairs.filter(differ).count()
}

#[test]
fn a_portrait_looks_the_same_wherever_the_camera_is() -> TestResult {
    let (mut stage, _) = with_portrait()?;
    // Leaves only the portrait, which has light of its own.
    let black = Vec3::ZERO;
    stage.world.sky = Sky {
        sun_colour: black,
        ambient: black,
        ground_ambient: black,
        ..Sky::default()
    };
    let before = picture(&mut stage)?;
    stage.world.camera.focus += vec3(3.3, -2.7, 0.4);
    stage.world.camera.yaw += 0.8;
    assert_eq!(
        redrawn(&before, &picture(&mut stage)?),
        0,
        "moved and turned"
    );
    // Far out, glyphs are made on a larger page, where an edge may be rounded elsewhere.
    for (pixels_per_metre, most) in [(48.0, 0), (150.0, 0), (30.0, 10)] {
        zoom(&mut stage, pixels_per_metre);
        let changed = redrawn(&before, &picture(&mut stage)?);
        assert!(changed <= most, "{changed} at {pixels_per_metre}");
    }
    Ok(())
}
