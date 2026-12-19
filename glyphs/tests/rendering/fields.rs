//! Simulations on the graphics card.

use glyphs::scene::{FIELD_CELLS, FieldId};

use super::*;

const METRES: f32 = 8.0;

#[derive(Settings)]
struct Drift {
    kept: f32,
}

impl FieldRule for Drift {
    const SHADER: GlyphShader = shader!("tests/shaders/drift.wgsl");

    fn steps_per_update(&self) -> u32 {
        2
    }
}

#[derive(Settings)]
struct Trace {
    field: FieldId,
}

impl Material for Trace {
    const SHADER: GlyphShader = shader!("tests/shaders/trace.wgsl");
}

/// Ground that shows its field, touched in the middle.
fn touched_ground(kept: f32) -> Result<Offscreen, Box<dyn Error + Send + Sync>> {
    let mut stage = stage_with(|app| {
        let (mesh, _) = checkered(app, vec3(METRES, METRES, 0.5));
        let ground = GlyphMaterial("trace".to_owned());
        let place = Transform::from_xyz(0.0, 0.0, -0.5);
        app.world_mut()
            .spawn((GridRole::Scenery, place, mesh, ground));
    })?;
    let area = Area::around(Vec2::ZERO, Vec2::splat(METRES));
    let field = the::<Fields>(&mut stage.app).add(area, Drift { kept })?;
    the::<Materials>(&mut stage.app).add("trace", Trace { field });
    let touch = Stamp {
        position: Vec2::ZERO,
        radius: 1.0,
        value: Vec4::ONE,
    };
    the::<Fields>(&mut stage.app).stamp(field, touch);
    Ok(stage)
}

/// The middle of everything lit, from the middle of the screen.
fn lit_middle(picture: &RgbaImage) -> Option<Vec2> {
    let lit = picture
        .enumerate_pixels()
        .filter(|(.., pixel)| is_lit(pixel));
    let places: Vec<Vec2> = lit.map(|(x, y, _)| vec2(x as f32, y as f32)).collect();
    let middle = places.iter().sum::<Vec2>() / places.len() as f32;
    let screen = vec2(SIZE[0] as f32, SIZE[1] as f32) / 2.0;
    (!places.is_empty()).then(|| middle - screen)
}

#[test]
fn a_touch_on_a_field_moves_as_its_rule_says() -> TestResult {
    const UPDATES: usize = 20;
    let mut stage = touched_ground(1.0)?;
    let before = lit_middle(&picture(&mut stage)?).ok_or("nothing is lit")?;
    assert!(before.length() < 10.0, "{before}");
    (0..UPDATES).try_for_each(|_| stage.update())?;
    let after = lit_middle(&stage.picture()?).ok_or("nothing is lit any more")?;
    let metres = (2 * UPDATES) as f32 * METRES / FIELD_CELLS as f32;
    let view = camera(&mut stage).view(SIZE);
    let wanted = view.to_pixels(Vec3::X * metres) - view.to_pixels(Vec3::ZERO);
    let moved = after - before;
    assert!(moved.distance(wanted) < 10.0, "{moved} and not {wanted}");
    Ok(())
}

#[test]
fn a_field_only_changes_in_updates() -> TestResult {
    let mut stage = touched_ground(0.9)?;
    let before = picture(&mut stage)?;
    assert!(before.pixels().any(is_lit));
    (0..20).try_for_each(|_| stage.draw(1.0))?;
    assert_eq!(differing(&before, &stage.picture()?, [0, 0]), 0);
    (0..20).try_for_each(|_| stage.update())?;
    assert!(!stage.picture()?.pixels().any(is_lit), "it fades");
    Ok(())
}
