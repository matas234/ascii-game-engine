//! Reflections.

use super::*;

#[derive(Settings)]
struct Glass;

impl Material for Glass {
    const SHADER: GlyphShader = shader!("tests/shaders/glass.wgsl");

    fn look(&self) -> Look {
        Look::default().mirror()
    }
}

/// A level mirror through the middle of the screen, and a box this high above it.
fn over_glass(height: f32) -> Result<RgbaImage, OffscreenError> {
    let mut stage = stage_with(|app| {
        add_checks(app);
        the::<Materials>(app).add("glass", Glass);
        the::<Sky>(app).ambient = Vec3::splat(0.5);
        let (mesh, _) = checkered(app, vec3(8.0, 8.0, 0.5));
        let glass = GlyphMaterial("glass".to_owned());
        let small = checkered(app, Vec3::splat(0.5));
        let world = app.world_mut();
        world.spawn((
            GridRole::Scenery,
            Transform::from_xyz(0.0, 0.0, -0.5),
            (mesh, glass),
        ));
        world.spawn((
            GridRole::Actor,
            Transform::from_xyz(0.0, 0.0, height),
            small,
        ));
    })?;
    picture(&mut stage)
}

/// How many pixels are lit in the upper and the lower half.
fn lit_halves(picture: &RgbaImage) -> [usize; 2] {
    let lit = picture
        .enumerate_pixels()
        .filter(|(.., pixel)| is_lit(pixel));
    let (upper, lower): (Vec<_>, Vec<_>) = lit.partition(|(_, y, _)| *y < SIZE[1] / 2);
    [upper.len(), lower.len()]
}

#[test]
fn a_mirror_shows_what_stands_before_it() -> TestResult {
    let [upper, lower] = lit_halves(&over_glass(1.0)?);
    assert!(upper > 100 && lower > 100, "{upper} above, {lower} below");
    Ok(())
}

#[test]
fn a_mirror_hides_what_is_behind_it() -> TestResult {
    assert_eq!(lit_halves(&over_glass(-1.5)?), [0, 0]);
    Ok(())
}
