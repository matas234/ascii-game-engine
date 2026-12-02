use std::f32::consts::{PI, TAU};
use std::time::Duration;

use engine::glam::{Quat, Vec2, Vec3, Vec4};
use engine::{Game, Glyph, Input, Scene};

const PIXELS_PER_UNIT: f32 = 22.0;
// A fixed top-down view, tilted to look north from the south.
const PITCH: f32 = 50.0 * PI / 180.0;
const RADIUS: f32 = 7.0;
// Radians a second, around the vertical axis.
const SPIN_SPEED: f32 = 0.35;
// Darkest to brightest, chosen by how much light a point gets.
const SHADES: [char; 9] = ['.', ':', '-', '=', '+', '*', '#', '%', '@'];
// Light that reaches the side facing away from the sun.
const AMBIENT: f32 = 0.12;
// Points this close to edge-on are skipped. They bunch up at the outline,
// where their glyphs would pile on top of each other.
const MIN_FACING: f32 = 0.2;
const SPHERE_COLOUR: Vec3 = Vec3::new(1.0, 0.55, 0.2);
const GROUND_COLOUR: Vec4 = Vec4::new(0.25, 0.3, 0.35, 1.0);
const GROUND_SPACING: f32 = 2.0;
const GROUND_REACH: i32 = 14;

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
        scene.camera.pixels_per_unit = PIXELS_PER_UNIT;
        scene.camera.pitch = PITCH;
        scene.camera.centre = Vec2::new(0.0, RADIUS * PITCH.tan());
        let towards = scene.camera.towards_camera();
        let rotation = Quat::from_rotation_z(self.spin);
        let sphere = surface_normals(RADIUS, scene.character_width())
            .filter_map(|normal| sphere_glyph(rotation * normal, towards));
        let mut glyphs: Vec<Glyph> = ground_glyphs().chain(sphere).collect();
        // Glyphs are drawn in order with a depth buffer, so farther ones go
        // first and nearer ones blend over them.
        let depth = |glyph: &Glyph| glyph.position.dot(towards);
        glyphs.sort_by(|first, second| depth(first).total_cmp(&depth(second)));
        for glyph in glyphs {
            scene.push(glyph);
        }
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

/// The glyph for the surface point with this normal, or `None` if it faces
/// away from the camera.
fn sphere_glyph(normal: Vec3, towards_camera: Vec3) -> Option<Glyph> {
    if normal.dot(towards_camera) < MIN_FACING {
        return None;
    }
    let sun = Vec3::new(-0.5, -0.4, 0.75).normalize();
    let light = AMBIENT + (1.0 - AMBIENT) * normal.dot(sun).max(0.0);
    let shade = ((light * SHADES.len() as f32) as usize).min(SHADES.len() - 1);
    let position = Vec3::new(0.0, 0.0, RADIUS) + normal * RADIUS;
    let colour = (SPHERE_COLOUR * light).extend(1.0);
    Some(Glyph::new(SHADES[shade], position, colour))
}

fn ground_glyphs() -> impl Iterator<Item = Glyph> {
    let cells = -GROUND_REACH..=GROUND_REACH;
    cells.clone().flat_map(move |row| {
        cells.clone().map(move |column| {
            let position = Vec2::new(column as f32, row as f32) * GROUND_SPACING;
            Glyph::new('·', position.extend(0.0), GROUND_COLOUR)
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

    #[test]
    fn the_far_side_is_hidden_and_the_lit_side_is_dense() {
        let towards = Vec3::Z;
        assert!(sphere_glyph(-Vec3::Z, towards).is_none());
        let sun_side = Vec3::new(-0.5, -0.4, 0.75).normalize();
        let lit = sphere_glyph(sun_side, towards).unwrap();
        let shaded = sphere_glyph(Vec3::new(0.6, 0.6, 0.53).normalize(), towards);
        assert_eq!(lit.character, '@');
        assert!(shaded.unwrap().character != '@');
    }
}
