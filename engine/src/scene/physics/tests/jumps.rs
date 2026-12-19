use super::*;

/// How high someone's feet are after each update of a jump.
fn jump(world: &mut World, id: ObjectId, height: f32, velocity: Vec2) -> Vec<f32> {
    walk(world, id, Vec2::ZERO, 0.2).unwrap();
    assert!(world.jump(id, height));
    let heights = (0..90).map(|_| {
        world.begin_tick(SECONDS);
        world.walk(id, velocity);
        position(world, id).z
    });
    heights.collect()
}

fn highest(heights: &[f32]) -> f32 {
    heights.iter().copied().fold(f32::MIN, f32::max)
}

#[test]
fn a_jump_gets_as_high_as_asked_and_lands() {
    for height in [0.05, 0.4, 1.2] {
        let mut world = world_with_floor();
        let id = person(&mut world, Vec3::ZERO);
        let heights = jump(&mut world, id, height, Vec2::ZERO);
        let top = highest(&heights);
        assert!((top - height).abs() < 0.04, "{top} instead of {height}");
        assert!(heights.last().unwrap().abs() < 0.03);
        assert_eq!(world.walk(id, Vec2::ZERO), Some(Footing::Ground));
    }
}

#[test]
fn nobody_jumps_off_the_air() {
    let mut world = world_with_floor();
    let id = person(&mut world, Vec3::ZERO);
    walk(&mut world, id, Vec2::ZERO, 0.2).unwrap();
    assert!(world.jump(id, 1.0));
    assert!(!world.jump(id, 1.0));
    let (_, footing) = walk(&mut world, id, Vec2::ZERO, 0.2).unwrap();
    assert_eq!(footing, Footing::Air);
    assert!(!world.jump(id, 1.0));
}

#[test]
fn a_person_jumps_onto_a_table() {
    let mut world = world_with_floor();
    let table = vec3(4.0, 4.0, 0.8);
    add(&mut world, table, vec3(3.0, 0.0, 0.0), &SOLID);
    let id = person(&mut world, Vec3::ZERO);
    let heights = jump(&mut world, id, 1.0, vec2(2.5, 0.0));
    assert!((heights.last().unwrap() - 0.8).abs() < 0.03);
}

#[test]
fn a_ceiling_ends_a_jump_at_once() {
    let mut world = world_with_floor();
    let ceiling = vec3(4.0, 4.0, 1.0);
    add(&mut world, ceiling, Vec3::Z * 2.1, &SOLID);
    let id = person(&mut world, Vec3::ZERO);
    let heights = jump(&mut world, id, 1.2, Vec2::ZERO);
    let top = highest(&heights);
    assert!((0.2..0.31).contains(&top), "{top}");
    let near_top = heights.iter().filter(|&&z| z > top - 0.05).count();
    assert!(near_top < 10, "hung on for {near_top} updates");
}

#[test]
fn only_characters_jump() {
    let mut world = world_with_floor();
    let crate_id = add(&mut world, Vec3::ONE, Vec3::ZERO, &crate_of(20.0));
    wait(&mut world, 0.1);
    assert!(!world.jump(crate_id, 1.0));
}

/// A flat square without any thickness that ends at x = 0.
fn sheet() -> Model {
    let corners = [(-4.0, -2.0), (0.0, -2.0), (0.0, 2.0), (-4.0, 2.0)];
    let vertices = corners.map(|(x, y)| Vertex {
        position: vec3(x, y, 0.0),
        ..Vertex::default()
    });
    let part = Part {
        material: "stone".to_owned(),
        texture: None,
        vertices: vertices.to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
    };
    Model::new(vec![part], None).unwrap()
}

#[test]
fn a_person_stands_on_the_rim_of_a_sheet() {
    let mut world = world_with_floor();
    let model = world.add_model(sheet()).unwrap();
    let sheet = world.spawn(Object::scenery(model).at(Vec3::Z * 0.06));
    world.add_body(sheet, &SOLID).unwrap();
    for centimetres in (0..=20).step_by(2) {
        let past_rim = centimetres as f32 / 100.0;
        let id = person(&mut world, vec3(past_rim, 0.0, 0.1));
        walk(&mut world, id, Vec2::ZERO, 0.5).unwrap();
        let hovers = (0..10).any(|_| {
            world.begin_tick(SECONDS);
            world.walk(id, Vec2::ZERO) == Some(Footing::Air)
        });
        assert!(!hovers, "{centimetres} centimetres past the rim");
        world.despawn(id);
    }
}
