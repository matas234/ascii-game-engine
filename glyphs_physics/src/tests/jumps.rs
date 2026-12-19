use super::*;

/// How high someone's feet are after each update of a jump.
fn jump(app: &mut App, person: Entity, height: f32, velocity: Vec2) -> Vec<f32> {
    walk(app, person, Vec2::ZERO, 0.2);
    assert!(try_jump(app, person, height));
    steer(app, person, velocity);
    let heights = (0..90).map(|_| {
        app.update();
        position(app, person).z
    });
    heights.collect()
}

fn highest(heights: &[f32]) -> f32 {
    heights.iter().copied().fold(f32::MIN, f32::max)
}

#[test]
fn a_jump_gets_as_high_as_asked_and_lands() {
    for height in [0.05, 0.4, 1.2] {
        let mut app = world_with_floor();
        let person = person(&mut app, Vec3::ZERO);
        let heights = jump(&mut app, person, height, Vec2::ZERO);
        let top = highest(&heights);
        assert!((top - height).abs() < 0.04, "{top} instead of {height}");
        assert!(heights.last().unwrap().abs() < 0.03);
        assert_eq!(footing(&app, person), Footing::Ground);
    }
}

#[test]
fn nobody_jumps_off_the_air() {
    let mut app = world_with_floor();
    let person = person(&mut app, Vec3::ZERO);
    walk(&mut app, person, Vec2::ZERO, 0.2);
    assert!(try_jump(&mut app, person, 1.0));
    assert!(!try_jump(&mut app, person, 1.0));
    let (_, footing) = walk(&mut app, person, Vec2::ZERO, 0.2);
    assert_eq!(footing, Footing::Air);
    assert!(!try_jump(&mut app, person, 1.0));
}

#[test]
fn a_person_jumps_onto_a_table() {
    let mut app = world_with_floor();
    let table = vec3(4.0, 4.0, 0.8);
    add(&mut app, table, vec3(3.0, 0.0, 0.0), SOLID);
    let person = person(&mut app, Vec3::ZERO);
    let heights = jump(&mut app, person, 1.0, vec2(2.5, 0.0));
    assert!((heights.last().unwrap() - 0.8).abs() < 0.03);
}

#[test]
fn a_ceiling_ends_a_jump_at_once() {
    let mut app = world_with_floor();
    let ceiling = vec3(4.0, 4.0, 1.0);
    add(&mut app, ceiling, Vec3::Z * 2.1, SOLID);
    let person = person(&mut app, Vec3::ZERO);
    let heights = jump(&mut app, person, 1.2, Vec2::ZERO);
    let top = highest(&heights);
    assert!((0.2..0.31).contains(&top), "{top}");
    let near_top = heights.iter().filter(|&&z| z > top - 0.05).count();
    assert!(near_top < 10, "hung on for {near_top} updates");
}

/// A flat square without any thickness that ends at x = 0.
fn sheet() -> Mesh {
    let corners = [(-4.0, -2.0), (0.0, -2.0), (0.0, 2.0), (-4.0, 2.0)];
    let corners = corners.map(|(x, y)| vec3(x, y, 0.0));
    mesh_of(corners.to_vec(), vec![0, 1, 2, 0, 2, 3])
}

#[test]
fn a_person_stands_on_the_rim_of_a_sheet() {
    let mut app = world_with_floor();
    add_mesh(&mut app, sheet(), Vec3::Z * 0.06, SOLID);
    for centimetres in (0..=20).step_by(2) {
        let past_rim = centimetres as f32 / 100.0;
        let person = person(&mut app, vec3(past_rim, 0.0, 0.1));
        walk(&mut app, person, Vec2::ZERO, 0.5);
        let hovers = (0..10).any(|_| {
            app.update();
            footing(&app, person) == Footing::Air
        });
        assert!(!hovers, "{centimetres} centimetres past the rim");
        app.world_mut().despawn(person);
    }
}
