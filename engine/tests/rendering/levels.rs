//! Levels come, go, and look the same far from the world's origin.

use super::*;

/// 16 km out both ways, where positions are rounded to 1 or 2 mm.
const FAR: Vec3 = vec3(16_000.0, -16_000.0, 0.0);

/// A floor with boxes on it, sparks over it and a lamp.
fn yard() -> Result<Level, ModelError> {
    let mut level = Level::new();
    let floor = block(vec3(30.0, 30.0, 0.5))?;
    let tall = block(vec3(1.0, 1.3, 1.6))?;
    level.spawn("floor", Object::scenery(floor).at(vec3(0.0, 0.0, -0.5)));
    level.spawn(
        "box",
        Object::scenery(tall.clone()).at(vec3(-1.1, 0.6, 0.0)),
    );
    level.spawn("walker", Object::actor(tall).at(vec3(1.0, -0.4, 0.0)));
    let roots = Root::in_box(vec3(-3.0, -3.0, 0.1), vec3(3.0, 3.0, 0.2), 200, 3);
    level.add_swarm(roots, Spark { colour: Vec3::X });
    let lamp = Light::at(vec3(-0.5, -1.0, 2.0)).reaching(5.0);
    level.add_light("lamp", lamp.with_shadows());
    Ok(level)
}

fn empty_stage() -> Result<Offscreen<Still>, OffscreenError> {
    Offscreen::new(SIZE, |world| {
        world.materials.add("checks", Checks { side: 0.5 });
        world.sky.ambient = Vec3::splat(0.5);
        Ok(Still)
    })
}

fn stage_at(
    at: Vec3,
) -> Result<(Offscreen<Still>, LevelId), Box<dyn Error + Send + Sync>> {
    let mut stage = empty_stage()?;
    let level = stage.world.add_level(&yard()?, at)?;
    stage.world.camera.focus = at;
    Ok((stage, level))
}

#[test]
fn a_level_shows_and_leaves_the_rest_as_it_was() -> TestResult {
    let (mut stage, _) = stage_at(Vec3::ZERO)?;
    let before = picture(&mut stage)?;
    let mut pile = Level::new();
    let small = block(vec3(0.6, 0.6, 0.8))?;
    pile.spawn("small", Object::scenery(small));
    let roots = Root::in_box(Vec3::ZERO, vec3(0.5, 0.5, 1.0), 50, 4);
    pile.add_swarm(roots, Spark { colour: Vec3::Y });
    let added = stage.world.add_level(&pile, vec3(0.0, -1.5, 0.0))?;
    let during = picture(&mut stage)?;
    let changed = differing(&before, &during, [0, 0]);
    let is_green = |pixel: &&Rgba<u8>| pixel.0[1] > 60 && pixel.0[0] < 20;
    assert!(during.pixels().filter(is_green).count() > 50);
    // Characters elsewhere stay the same.
    assert!((500..20_000).contains(&changed), "{changed}");
    stage.world.remove_level(added);
    assert_eq!(differing(&before, &picture(&mut stage)?, [0, 0]), 0);
    Ok(())
}

#[test]
fn a_still_world_does_not_shimmer_16_km_out() -> TestResult {
    let (mut stage, _) = stage_at(FAR)?;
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
    let mut stage = empty_stage()?;
    stage.world.sky.sun_colour = Vec3::ZERO;
    let mut level = Level::new();
    let model = block(vec3(1.0, 1.3, 1.6))?;
    level.spawn("walker", Object::actor(model));
    let id = stage.world.add_level(&level, FAR)?;
    stage.world.camera.focus = FAR;
    let before = picture(&mut stage)?;
    assert!(before.pixels().any(is_lit));
    let walker = stage
        .world
        .level(id)
        .and_then(|level| level.object("walker"));
    let right = stage.world.camera.axes().right;
    for pixels in [1, 7, 20] {
        let actor = stage.world.object_mut(walker.unwrap()).unwrap();
        actor.teleport(Transform {
            position: FAR + right * pixels as f32 / PIXELS_PER_METRE,
            ..actor.transform
        });
        let after = picture(&mut stage)?;
        assert_eq!(differing(&before, &after, [pixels, 0]), 0, "{pixels}");
    }
    Ok(())
}
