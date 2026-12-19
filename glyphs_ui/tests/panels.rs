//! Draws panels over a small world without a window. Needs a graphics card.

#[path = "panels/input.rs"]
mod input;

use std::error::Error;

use bevy::prelude::*;
use glyphs::image::{Rgba, RgbaImage};
use glyphs::offscreen::{Offscreen, OffscreenError};
use glyphs::prelude::*;
use glyphs_ui::prelude::*;

type TestResult = Result<(), Box<dyn Error + Send + Sync>>;

const SIZE: [u32; 2] = [480, 320];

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

/// The panel that is shown, and what is in it.
#[derive(Resource)]
struct Shown {
    panel: Panel,
    portrait: Option<Portrait>,
}

fn show(shown: Res<Shown>, mut ui: Ui) {
    ui.panel(shown.panel.clone(), |ui| {
        if let Some(portrait) = shown.portrait {
            ui.portrait(portrait);
        }
    });
}

fn add_box(app: &mut App, size: Vec3) -> (Mesh3d, GlyphMaterial) {
    let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
    let mesh = Mesh::from(Cuboid::from_size(size));
    // White would glow over the panel's edge.
    let grey = vec![[0.8, 0.8, 0.8, 1.0]; mesh.count_vertices()];
    let mesh = meshes.add(mesh.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, grey));
    (Mesh3d(mesh), GlyphMaterial("checks".to_owned()))
}

/// A floor with a box on it, and a panel over them.
fn stage(panel: Panel) -> Result<Offscreen, OffscreenError> {
    let mut stage = Offscreen::new(SIZE, "", |app| {
        app.add_plugins(GlyphUiPlugin)
            .insert_resource(Time::<Fixed>::from_hz(60.0))
            .insert_resource(Shown {
                panel,
                portrait: None,
            })
            .add_glyph_material("checks", Checks { side: 0.5 })
            .add_systems(Update, show);
        let floor = add_box(app, vec3(30.0, 30.0, 0.5));
        let tall = add_box(app, vec3(1.0, 1.3, 1.6));
        let world = app.world_mut();
        world.resource_mut::<Sky>().ambient = Vec3::splat(0.5);
        world.spawn(GlyphCamera::default());
        world.spawn((
            GridRole::Scenery,
            Transform::from_xyz(0.0, 0.0, -0.25),
            floor,
        ));
        world.spawn((GridRole::Actor, Transform::from_xyz(1.0, -0.4, 0.8), tall));
    })?;
    stage.update()?;
    Ok(stage)
}

/// In the corner, 200 by 160 pixels.
fn corner_panel(backdrop: Backdrop) -> Panel {
    Panel::hud("corner").wide(20).high(10).backdrop(backdrop)
}

fn picture(stage: &mut Offscreen) -> Result<RgbaImage, OffscreenError> {
    stage.draw(1.0)?;
    stage.picture()
}

fn is_lit(pixel: &Rgba<u8>) -> bool {
    pixel.0[..3].iter().any(|&channel| channel > 24)
}

/// How many pixels have ink in them, behind the panel and beside it.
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
        Ok(lit_beside(&stage(corner_panel(backdrop))?.picture()?))
    };
    let [clear, beside] = lit(Backdrop::Clear)?;
    assert!(clear > 1000, "{clear}");
    assert_eq!(lit(Backdrop::Opaque)?, [0, beside]);
    let [dimmed, still_beside] = lit(Backdrop::Dimmed(0.1))?;
    assert!(dimmed > 0 && dimmed < clear, "{dimmed} of {clear}");
    assert_eq!(still_beside, beside);
    Ok(())
}

/// A panel with a portrait of a thing that is hidden in the world.
fn with_portrait() -> Result<(Offscreen, Entity), OffscreenError> {
    let mut stage = stage(corner_panel(Backdrop::Opaque))?;
    let tall = add_box(&mut stage.app, vec3(1.0, 1.3, 1.6));
    let world = stage.app.world_mut();
    let thing = world.spawn((GridRole::Actor, Visibility::Hidden, tall));
    let thing = thing.id();
    let portrait = Portrait::of(thing).turned(-0.7).from_above(0.6);
    world.resource_mut::<Shown>().portrait = Some(portrait);
    stage.update()?;
    Ok((stage, thing))
}

#[test]
fn a_portrait_shows_a_thing_that_the_world_does_not() -> TestResult {
    let (mut stage, thing) = with_portrait()?;
    assert!(lit_beside(&stage.picture()?)[0] > 1000);
    assert!(stage.counts()?.portrait_glyphs > 50);
    stage.app.world_mut().despawn(thing);
    assert_eq!(lit_beside(&picture(&mut stage)?)[0], 0);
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

fn change_camera(stage: &mut Offscreen, change: impl FnOnce(&mut GlyphCamera)) {
    let world = stage.app.world_mut();
    let mut cameras = world.query::<&mut GlyphCamera>();
    change(&mut cameras.single_mut(world).expect("a stage has one camera"));
}

#[test]
fn a_portrait_looks_the_same_wherever_the_camera_is() -> TestResult {
    let (mut stage, _) = with_portrait()?;
    // Leaves only the portrait, which has light of its own.
    let black = Vec3::ZERO;
    stage.app.insert_resource(Sky {
        sun_colour: black,
        ambient: black,
        ground_ambient: black,
        ..default()
    });
    let before = picture(&mut stage)?;
    assert!(lit_beside(&before)[0] > 1000);
    change_camera(&mut stage, |camera| {
        camera.focus += vec3(3.3, -2.7, 0.4);
        camera.yaw += 0.8;
    });
    let moved = redrawn(&before, &picture(&mut stage)?);
    assert_eq!(moved, 0, "moved and turned");
    change_camera(&mut stage, |camera| {
        camera.projection = GlyphProjection::Orthographic {
            pixels_per_metre: 30.0,
        };
    });
    let zoomed = redrawn(&before, &picture(&mut stage)?);
    assert_eq!(zoomed, 0, "zoomed out");
    Ok(())
}
