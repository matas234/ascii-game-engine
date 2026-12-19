//! Models from glTF files.

use super::*;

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
fn a_missing_model_is_an_error() -> TestResult {
    let mut stage = stage_with(|app| {
        let file = the::<AssetServer>(app).load("missing.gltf");
        app.world_mut().spawn(GlyphModel(file));
    })?;
    let error = stage.finish_loading().unwrap_err();
    assert!(error.to_string().contains("missing.gltf"), "{error}");
    Ok(())
}

#[test]
fn a_texture_colours_glyphs_the_right_way_up() -> TestResult {
    let mut stage = stage_with(|app| {
        the::<Materials>(app).add("checks", Checks { side: 100.0 });
        the::<Sky>(app).ambient = Vec3::splat(2.0);
        let file = the::<AssetServer>(app).load("sign.gltf");
        let axes = GlyphCamera::default().axes();
        let towards_camera = Mat3::from_cols(axes.right, axes.up, -axes.forward);
        let place = Transform {
            rotation: Quat::from_mat3(&towards_camera),
            scale: Vec3::splat(5.0),
            ..default()
        };
        app.world_mut()
            .spawn((GlyphModel(file), GridRole::Scenery, place));
    })?;
    stage.finish_loading()?;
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
