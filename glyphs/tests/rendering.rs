//! Draws small worlds without a window and looks at the pixels. Needs a graphics card.

#[path = "rendering/far_out.rs"]
mod far_out;
#[path = "rendering/fields.rs"]
mod fields;
#[path = "rendering/levels.rs"]
mod levels;
#[path = "rendering/mirrors.rs"]
mod mirrors;
#[path = "rendering/models.rs"]
mod models;

use std::error::Error;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use glyphs::image::{Rgba, RgbaImage};
use glyphs::offscreen::{Offscreen, OffscreenError};
use glyphs::prelude::*;

type TestResult = Result<(), Box<dyn Error + Send + Sync>>;

const SIZE: [u32; 2] = [480, 320];
const PIXELS_PER_METRE: f32 = 64.0;
const MODELS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/models");

#[derive(Settings)]
struct Checks {
    side: f32,
}

impl Material for Checks {
    const SHADER: GlyphShader = shader!("tests/shaders/checks.wgsl");

    fn look(&self) -> Look {
        Look::default().outlined(Outline::Creases)
    }
}

#[derive(Settings)]
struct Spark {
    colour: Vec3,
}

impl SwarmRule for Spark {
    const SHADER: GlyphShader = shader!("tests/shaders/spark.wgsl");
}

#[derive(Settings)]
struct Scaled {
    scale: f32,
}

impl SwarmRule for Scaled {
    const SHADER: GlyphShader = shader!("tests/shaders/scaled.wgsl");
}

#[derive(Settings)]
struct Leaf {
    give: f32,
}

impl SwarmRule for Leaf {
    const SHADER: GlyphShader = shader!("tests/shaders/leaf.wgsl");
}

/// Stands a little in front of its root.
#[derive(Settings)]
struct Cover {
    solid: u32,
}

impl SwarmRule for Cover {
    const SHADER: GlyphShader = shader!("tests/shaders/cover.wgsl");
}

#[derive(Settings)]
struct Puff;

impl BurstRule for Puff {
    const SHADER: GlyphShader = shader!("tests/shaders/puff.wgsl");

    fn seconds(&self) -> f32 {
        0.5
    }
}

#[derive(Settings)]
struct Broken;

impl Material for Broken {
    const SHADER: GlyphShader = shader!("tests/shaders/broken.wgsl");
}

/// Four corners, as position, normal and uv.
type Face = [(Vec3, Vec3, Vec2); 4];

fn face(corner: Vec3, across: Vec3, up: Vec3) -> Face {
    let normal = across.cross(up).normalize();
    [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(u, v)| {
        let uv = vec2(u * across.length(), 1.0 - v * up.length());
        (corner + across * u + up * v, normal, uv)
    })
}

/// The top and the two sides of a box that face the camera.
fn block(size: Vec3) -> Mesh {
    let (x, y, z) = (Vec3::X * size.x, Vec3::Y * size.y, Vec3::Z * size.z);
    let corner = -(x + y) / 2.0;
    let faces = [
        face(corner + z, x, y),
        face(corner, x, z),
        face(corner + y, -y, z),
    ];
    let corners = || faces.iter().flatten();
    let positions: Vec<Vec3> = corners().map(|corner| corner.0).collect();
    let normals: Vec<Vec3> = corners().map(|corner| corner.1).collect();
    let uvs: Vec<Vec2> = corners().map(|corner| corner.2).collect();
    let colours = vec![[0.8, 0.8, 0.8, 1.0]; positions.len()];
    let first_corners = [0, 4, 8].into_iter();
    let indices = first_corners.flat_map(|at| [0, 1, 2, 0, 2, 3].map(|next| at + next));
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    .with_inserted_indices(Indices::U32(indices.collect()))
}

/// The resource, which the plugins have added.
fn the<R: Resource<Mutability = bevy::ecs::component::Mutable>>(
    app: &mut App,
) -> Mut<'_, R> {
    app.world_mut().resource_mut::<R>()
}

/// What a checkered box is made of.
fn checkered(app: &mut App, size: Vec3) -> (Mesh3d, GlyphMaterial) {
    let mesh = the::<Assets<Mesh>>(app).add(block(size));
    (Mesh3d(mesh), GlyphMaterial("checks".to_owned()))
}

fn add_checks(app: &mut App) {
    the::<Materials>(app).add("checks", Checks { side: 0.5 });
}

fn fill(app: &mut App) {
    add_checks(app);
    the::<Sky>(app).ambient = Vec3::splat(0.5);
    let floor = checkered(app, vec3(30.0, 30.0, 0.5));
    let tall = checkered(app, vec3(1.0, 1.3, 1.6));
    let world = app.world_mut();
    world.spawn((
        GridRole::Scenery,
        Transform::from_xyz(0.0, 0.0, -0.5),
        floor,
    ));
    world.spawn((
        GridRole::Scenery,
        Transform::from_xyz(-1.1, 0.6, 0.0),
        tall.clone(),
    ));
    world.spawn((GridRole::Actor, Transform::from_xyz(1.0, -0.4, 0.0), tall));
}

/// A world with a camera and whatever `start` adds to it.
fn stage_with(start: impl FnOnce(&mut App)) -> Result<Offscreen, OffscreenError> {
    Offscreen::new(SIZE, MODELS, |app| {
        app.insert_resource(Time::<Fixed>::from_hz(60.0));
        app.world_mut().spawn(GlyphCamera::default());
        start(app);
    })
}

fn stage() -> Result<Offscreen, OffscreenError> {
    stage_with(fill)
}

fn camera(stage: &mut Offscreen) -> Mut<'_, GlyphCamera> {
    let world = stage.app.world_mut();
    let mut cameras = world.query::<&mut GlyphCamera>();
    cameras.single_mut(world).expect("a stage has one camera")
}

fn right_of_camera(stage: &mut Offscreen) -> Vec3 {
    camera(stage).axes().right
}

fn picture(stage: &mut Offscreen) -> Result<RgbaImage, OffscreenError> {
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

fn pan(stage: &mut Offscreen, right: f32, up: f32) {
    let mut camera = camera(stage);
    let axes = camera.axes();
    let zoom = camera.view(SIZE).pixels_per_metre;
    camera.focus += (axes.right * right + axes.up * up) / zoom;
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
    stage.update()?;
    pan(&mut stage, 8.0, 0.0);
    for (between, moved) in [(0.0, 0), (0.25, -2), (0.5, -4), (1.0, -8)] {
        stage.draw(between)?;
        let changed = differing(&before, &stage.picture()?, [moved, 0]);
        assert_eq!(changed, 0, "{between} of the way");
    }
    let world = stage.app.world_mut();
    let mut previous = world.query::<&mut PreviousCamera>();
    previous.single_mut(world)?.0 = None;
    stage.draw(0.0)?;
    assert_eq!(differing(&before, &stage.picture()?, [-8, 0]), 0);
    Ok(())
}

fn zoom_out(stage: &mut Offscreen) {
    camera(stage).projection = GlyphProjection::Orthographic {
        pixels_per_metre: 30.0,
    };
}

#[test]
fn glyphs_do_not_shimmer_when_zoomed_out_either() -> TestResult {
    let mut stage = stage()?;
    zoom_out(&mut stage);
    let before = picture(&mut stage)?;
    pan(&mut stage, 23.0, 11.0);
    assert_eq!(differing(&before, &picture(&mut stage)?, [-23, 11]), 0);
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
    let mut stage = stage_with(|app| {
        add_checks(app);
        the::<Sky>(app).sun_colour = Vec3::ZERO;
        the::<Sky>(app).ambient = Vec3::splat(0.5);
        let tall = checkered(app, vec3(1.0, 1.3, 1.6));
        app.world_mut().spawn((GridRole::Actor, tall));
    })?;
    let before = picture(&mut stage)?;
    assert!(before.pixels().any(is_lit));
    let step = right_of_camera(&mut stage) * 7.0 / PIXELS_PER_METRE;
    move_actor(&mut stage, step)?;
    assert_eq!(differing(&before, &picture(&mut stage)?, [7, 0]), 0);
    Ok(())
}

fn move_actor(stage: &mut Offscreen, to: Vec3) -> TestResult {
    let world = stage.app.world_mut();
    let mut actors =
        world.query::<(&GridRole, &mut Transform, &mut PreviousTransform)>();
    let mut actors = actors.iter_mut(world);
    let actor = actors.find(|(role, ..)| **role == GridRole::Actor);
    let (_, mut transform, mut previous) = actor.ok_or("there is no actor")?;
    transform.translation = to;
    previous.0 = None;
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
        let mut stage = stage_with(|app| {
            fill(app);
            let low = vec3(-1.0, -1.0, height);
            let roots = Root::in_box(low, low + vec3(2.0, 2.0, 0.1), 500, 3);
            the::<Swarms>(app).add(roots, Spark { colour: Vec3::X });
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
        let mut stage = stage_with(|app| {
            let roots = Root::in_box(Vec3::ZERO, Vec3::ZERO, 1, 1);
            the::<Swarms>(app).add(roots, Scaled { scale });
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
        let mut stage = stage_with(|app| {
            let roots = Root::in_box(Vec3::ZERO, Vec3::ZERO, 1, 1);
            the::<Swarms>(app).add(roots.clone(), Spark { colour: Vec3::X });
            the::<Swarms>(app).add(roots, Cover { solid });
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
        let mut stage = stage_with(|app| {
            let right = GlyphCamera::default().axes().right;
            *the::<Wind>(app) = Wind {
                direction: right.y.atan2(right.x),
                strength,
                gusts: 0.0,
                volatility: 0.0,
                ..Wind::default()
            };
            let roots = Root::in_box(Vec3::ZERO, Vec3::ZERO, 1, 1);
            the::<Swarms>(app).add(roots, Leaf { give: 0.1 });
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
    let mut stage = stage_with(|app| {
        let puff = the::<Bursts>(app).add(Puff);
        let burst = Burst {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            spread: 2.0,
            count: 100,
        };
        the::<Bursts>(app).set_off(puff, burst);
    })?;
    let wait = |stage: &mut Offscreen, updates: usize| {
        (0..updates).try_for_each(|_| stage.update())
    };
    wait(&mut stage, 6)?;
    let early = lit_size(&picture(&mut stage)?);
    wait(&mut stage, 18)?;
    let late = lit_size(&picture(&mut stage)?);
    assert!(
        early[0] > 10 && late[0] > early[0] * 2,
        "{early:?} {late:?}"
    );
    wait(&mut stage, 12)?;
    assert_eq!(lit_size(&picture(&mut stage)?), [0, 0]);
    Ok(())
}

#[test]
fn a_broken_shader_is_an_error_that_names_its_file() -> TestResult {
    let mut stage = stage()?;
    the::<Materials>(&mut stage.app).add("broken", Broken);
    let error = stage.draw(1.0).unwrap_err();
    assert!(matches!(error, OffscreenError::Render(_)));
    let message = error.to_string();
    assert!(message.contains("broken.wgsl"), "{message}");
    assert!(message.contains("missing_function"), "{message}");
    Ok(())
}

/// Changed pixels for each lit one, from frame to frame while the camera moves.
fn restlessness(
    stage: &mut Offscreen,
    step: fn(&mut GlyphCamera),
) -> Result<f32, OffscreenError> {
    const FRAMES: usize = 6;
    let pictures = (0..FRAMES)
        .map(|_| {
            step(&mut camera(stage));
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
fn far_stage() -> Result<Offscreen, OffscreenError> {
    let mut stage = stage()?;
    camera(&mut stage).focus = vec3(10.0, 10.0, 0.0);
    Ok(stage)
}

#[test]
fn glyphs_stay_in_place_while_the_camera_turns() -> TestResult {
    let changed = restlessness(&mut far_stage()?, |camera| camera.yaw += 0.002)?;
    assert!(changed < 0.25, "{changed}");
    Ok(())
}

#[test]
fn glyphs_stay_in_place_while_the_camera_zooms() -> TestResult {
    let zoom = |camera: &mut GlyphCamera| {
        if let GlyphProjection::Orthographic { pixels_per_metre } =
            &mut camera.projection
        {
            *pixels_per_metre *= 1.002;
        }
    };
    let changed = restlessness(&mut far_stage()?, zoom)?;
    assert!(changed < 0.25, "{changed}");
    Ok(())
}
