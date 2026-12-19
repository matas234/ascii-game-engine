//! The world looks the same far from its origin.

use super::*;

/// 16 km out both ways, where positions are rounded to 1 or 2 mm.
const FAR: Vec3 = vec3(16_000.0, -16_000.0, 0.0);

/// A floor with boxes on it, sparks over it and a lamp, all children of one place.
fn add_yard(app: &mut App, at: Vec3) {
    fill(app);
    let things = app.world_mut().query_filtered::<Entity, With<GridRole>>();
    let things: Vec<Entity> = { things }.iter(app.world()).collect();
    let lamp = GlyphLight {
        radius: 5.0,
        casts_shadows: true,
        ..default()
    };
    app.world_mut()
        .spawn((Transform::from_translation(at), Visibility::default()))
        .add_children(&things)
        .with_child((lamp, Transform::from_xyz(-0.5, -1.0, 2.0)));
    let roots = Root::in_box(vec3(-3.0, -3.0, 0.1), vec3(3.0, 3.0, 0.2), 200, 3);
    the::<Swarms>(app).add_at(at, roots, Spark { colour: Vec3::X });
}

#[test]
fn a_still_world_does_not_shimmer_16_km_out() -> TestResult {
    let mut stage = stage_with(|app| add_yard(app, FAR))?;
    camera(&mut stage).focus = FAR;
    let before = picture(&mut stage)?;
    let lit = before.pixels().filter(|pixel| is_lit(pixel)).count();
    pan(&mut stage, 23.0, 11.0);
    let changed = differing(&before, &picture(&mut stage)?, [-23, 11]);
    // A glyph or two, where light on a shadow's edge is rounded the other way.
    assert!(lit > 10_000 && changed * 200 < lit, "{changed} of {lit}");
    Ok(())
}

#[test]
fn an_actor_carries_its_glyphs_along_16_km_out() -> TestResult {
    let mut stage = stage_with(|app| {
        add_checks(app);
        the::<Sky>(app).sun_colour = Vec3::ZERO;
        the::<Sky>(app).ambient = Vec3::splat(0.5);
        let tall = checkered(app, vec3(1.0, 1.3, 1.6));
        app.world_mut().spawn((
            GridRole::Actor,
            Transform::from_translation(FAR),
            tall,
        ));
    })?;
    camera(&mut stage).focus = FAR;
    let before = picture(&mut stage)?;
    assert!(before.pixels().any(is_lit));
    let right = right_of_camera(&mut stage);
    for pixels in [1, 7, 20] {
        move_actor(&mut stage, FAR + right * pixels as f32 / PIXELS_PER_METRE)?;
        let after = picture(&mut stage)?;
        assert_eq!(differing(&before, &after, [pixels, 0]), 0, "{pixels}");
    }
    Ok(())
}

#[test]
fn things_come_and_go_and_leave_the_rest_as_it_was() -> TestResult {
    let mut stage = stage_with(|app| add_yard(app, Vec3::ZERO))?;
    let before = picture(&mut stage)?;
    let small = checkered(&mut stage.app, vec3(0.6, 0.6, 0.8));
    let place = Transform::from_xyz(0.0, -1.5, 0.0);
    let added = stage
        .app
        .world_mut()
        .spawn((GridRole::Scenery, place, small));
    let added = added.id();
    let changed = differing(&before, &picture(&mut stage)?, [0, 0]);
    // Characters elsewhere stay the same.
    assert!((500..20_000).contains(&changed), "{changed}");
    stage.app.world_mut().despawn(added);
    assert_eq!(differing(&before, &picture(&mut stage)?, [0, 0]), 0);
    Ok(())
}
