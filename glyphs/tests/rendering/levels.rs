//! Levels arrive whole, can be furnished, and leave nothing behind.

use bevy::ecs::system::RunSystemOnce;

use super::*;

const AT: Vec3 = vec3(0.5, -1.0, 0.25);

/// The levels that have told that they are ready.
#[derive(Default, Resource)]
struct Ready(Vec<Entity>);

/// A floor of turf whose top is at the level's origin, with a box and some markers.
fn stage_with_yard() -> Result<(Offscreen, Entity), OffscreenError> {
    let mut stage = stage_with(|app| {
        fill(app);
        for name in ["turf", "wood"] {
            the::<Materials>(app).add(name, Checks { side: 0.3 });
        }
        app.init_resource::<Ready>().add_observer(
            |ready: On<LevelReady>, mut levels: ResMut<Ready>| {
                levels.0.push(ready.entity);
            },
        );
    })?;
    let file = the::<AssetServer>(&mut stage.app).load("yard.gltf");
    let place = Transform::from_translation(AT);
    let level = stage.app.world_mut().spawn((GlyphLevel(file), place)).id();
    stage.finish_loading()?;
    Ok((stage, level))
}

fn see<T: 'static, M>(
    stage: &mut Offscreen,
    look: impl IntoSystem<(), T, M> + 'static,
) -> T {
    let seen = stage.app.world_mut().run_system_once(look);
    seen.unwrap_or_else(|error| panic!("{error}"))
}

#[test]
fn a_level_tells_when_its_objects_and_markers_are_there() -> TestResult {
    let (mut stage, level) = stage_with_yard()?;
    assert_eq!(stage.app.world().resource::<Ready>().0, [level]);
    let objects = see(
        &mut stage,
        move |children: Query<&Children>, names: Query<&Name, With<GridRole>>| {
            let below = children.iter_descendants(level);
            let names = below.filter_map(|object| names.get(object).ok());
            names.map(ToString::to_string).collect::<Vec<_>>()
        },
    );
    assert_eq!(objects, ["floor", "box"]);
    let lid = see(&mut stage, move |markers: Markers| {
        assert!(markers.find(level, "box").is_none());
        markers.find(level, "lid")
    });
    let lid = lid.ok_or("the lid is missing")?;
    // It lies on a box, and places count from the level.
    assert!(lid.transform.translation.distance(vec3(2.0, 1.0, 1.5)) < 1e-5);
    assert!(lid.extras.value.contains("#ff8800"), "{:?}", lid.extras);
    let posts = see(&mut stage, move |markers: Markers| {
        markers.starting_with(level, "post")
    });
    let names: Vec<_> = posts.iter().map(|post| post.name.as_str()).collect();
    assert_eq!(names, ["post", "post.001"]);
    Ok(())
}

#[test]
fn roots_grow_on_the_top_and_sides_of_a_material() -> TestResult {
    let (mut stage, level) = stage_with_yard()?;
    let mut roots = |material: &'static str| {
        see(&mut stage, move |faces: Faces| {
            faces.roots_on(level, material, 2.0, 7)
        })
    };
    let turf = roots("turf");
    // Twice 10 by 10 and four times 10 by 1, at two to a square metre.
    assert!((420..540).contains(&turf.len()), "{}", turf.len());
    let highest = turf.iter().map(|root| root.position.z).fold(-9.0, f32::max);
    assert!(highest.abs() < 1e-5, "{highest}");
    assert_eq!(turf, roots("turf"));
    assert!(roots("sand").is_empty());
    Ok(())
}

#[test]
fn a_level_shows_and_leaves_the_rest_as_it_was() -> TestResult {
    let mut stage = stage()?;
    let before = picture(&mut stage)?;
    let (mut stage, level) = stage_with_yard()?;
    let roots = Root::in_box(Vec3::Z, vec3(0.5, 0.5, 2.0), 50, 4);
    let swarm = the::<Swarms>(&mut stage.app).add(roots, Spark { colour: Vec3::Y });
    let world = stage.app.world_mut();
    world.spawn((GlyphSwarm(swarm), ChildOf(level)));
    let during = picture(&mut stage)?;
    let is_green = |pixel: &&Rgba<u8>| pixel.0[1] > 60 && pixel.0[0] < 20;
    assert!(during.pixels().filter(is_green).count() > 50);
    assert!(differing(&before, &during, [0, 0]) > 500);
    stage.app.world_mut().despawn(level);
    assert_eq!(differing(&before, &picture(&mut stage)?, [0, 0]), 0);
    Ok(())
}
