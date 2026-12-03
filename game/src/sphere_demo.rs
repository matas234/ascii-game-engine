use std::f32::consts::{PI, TAU};
use std::time::Duration;

use engine::glam::{Vec2, Vec3};
use engine::{Game, Input, Scene};

use engine::world::material::Shaded;
use engine::world::occlusion::ViewAxes;
use engine::world::scatter::{Anchor, SurfacePoint};
use engine::world::shading::{
    Placement, View, aim_camera, ground_glyphs, point_glyphs, push_back_to_front,
};

const PIXELS_PER_UNIT: f32 = 22.0;
const RADIUS: f32 = 7.0;
// Radians a second, around the vertical axis.
const SPIN_SPEED: f32 = 0.35;
const SPHERE_COLOUR: Vec3 = Vec3::new(1.0, 0.55, 0.2);

/// A lit sphere made of glyphs fixed to its surface, turning slowly over a
/// dotted ground under a fixed, tilted camera.
pub struct SphereDemo {
    spin: f32,
}

impl SphereDemo {
    pub fn new() -> Self {
        Self { spin: 0.0 }
    }
}

impl Game for SphereDemo {
    fn update(&mut self, step: Duration, _input: &Input) {
        self.spin = (self.spin + SPIN_SPEED * step.as_secs_f32()) % TAU;
    }

    fn draw(&self, scene: &mut Scene) {
        let centre = Vec3::new(0.0, 0.0, RADIUS);
        aim_camera(scene, PIXELS_PER_UNIT, centre);
        let points: Vec<SurfacePoint> =
            surface_normals(RADIUS, scene.character_width())
                .map(|normal| SurfacePoint {
                    position: normal * RADIUS,
                    normal,
                    uv: Vec2::ZERO,
                    colour: SPHERE_COLOUR,
                    anchor: Anchor::default(),
                })
                .collect();
        let view = View {
            axes: ViewAxes::of(&scene.camera),
            depth: None,
            time: 0.0,
            character_width: scene.character_width(),
            actors: &[],
        };
        let placement = Placement::turned(self.spin, centre);
        let sphere = point_glyphs(&points, placement, &view, &Shaded);
        let glyphs = ground_glyphs().chain(sphere).collect();
        push_back_to_front(scene, glyphs);
    }
}

/// Unit normals of points spread over a sphere of `radius`, about one
/// character apart: rings one character tall, each split into cells one
/// character wide. They are fixed to the surface, so they turn with it.
fn surface_normals(radius: f32, character_width: f32) -> impl Iterator<Item = Vec3> {
    let rings = (PI * radius).round() as u32;
    (0..rings).flat_map(move |ring| {
        let latitude = -PI / 2.0 + (ring as f32 + 0.5) / rings as f32 * PI;
        let circumference = TAU * radius * latitude.cos();
        let count = (circumference / character_width).round().max(1.0) as u32;
        (0..count).map(move |cell| {
            let longitude = cell as f32 / count as f32 * TAU;
            let across = Vec2::from_angle(longitude) * latitude.cos();
            across.extend(latitude.sin())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_cover_the_sphere_about_a_character_apart() {
        let normals: Vec<Vec3> = surface_normals(RADIUS, 0.5).collect();
        let area = 4.0 * PI * RADIUS * RADIUS;
        let per_point = area / normals.len() as f32;
        assert!((0.4..0.6).contains(&per_point), "{per_point} per point");
        assert!(normals.iter().all(|n| (n.length() - 1.0).abs() < 1e-5));
    }
}
