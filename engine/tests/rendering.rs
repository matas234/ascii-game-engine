//! Draws small worlds without a window and looks at the pixels. Needs a graphics card.

use std::error::Error;

use engine::asset::{Model, ModelError, Part, Vertex};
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

fn picture(stage: &mut Offscreen<Still>) -> Result<RgbaImage, OffscreenError> {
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

fn zoom_out(stage: &mut Offscreen<Still>) {
    stage.world.camera.projection = Projection::Orthographic {
        pixels_per_metre: 30.0,
    };
}

#[test]
fn shrunken_glyphs_do_not_shimmer_either() -> TestResult {
    let mut stage = stage()?;
    zoom_out(&mut stage);
    let before = picture(&mut stage)?;
    pan(&mut stage, 23.0, 11.0);
    assert_eq!(differing(&before, &picture(&mut stage)?, [-23, 11]), 0);
    Ok(())
}

#[test]
fn zooming_out_packs_glyphs_closer() -> TestResult {
    let mut stage = stage()?;
    zoom_out(&mut stage);
    stage.draw(1.0)?;
    let shrunken = stage.counts()?.glyphs;
    stage.world.camera.full_size_zoom = 0.0;
    stage.draw(1.0)?;
    let full = stage.counts()?.glyphs;
    assert!(shrunken > 4 * full, "{shrunken} {full}");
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
