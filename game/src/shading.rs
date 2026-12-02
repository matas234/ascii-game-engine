use std::f32::consts::PI;

use engine::glam::{Vec2, Vec3, Vec4};
use engine::{Glyph, Scene};

// A fixed top-down view, tilted to look north from the south.
pub const PITCH: f32 = 50.0 * PI / 180.0;
// Darkest to brightest, chosen by how much light a point gets.
const SHADES: [char; 9] = ['.', ':', '-', '=', '+', '*', '#', '%', '@'];
// Light that reaches the side facing away from the sun.
const AMBIENT: f32 = 0.12;
// The share of a glyph's colour that light takes away in full shadow. The
// character already shows how dark a point is, so the colour dims less.
const SHADOW_DIMMING: f32 = 0.5;
// Points this close to edge-on are skipped. They bunch up at the outline,
// where their glyphs would pile on top of each other.
const MIN_FACING: f32 = 0.2;
const GROUND_COLOUR: Vec4 = Vec4::new(0.25, 0.3, 0.35, 1.0);
const GROUND_SPACING: f32 = 2.0;
const GROUND_REACH: i32 = 14;

/// Tilts the camera to `PITCH` and centres the screen on `target`.
pub fn aim_camera(scene: &mut Scene, pixels_per_unit: f32, target: Vec3) {
    scene.camera.pixels_per_unit = pixels_per_unit;
    scene.camera.pitch = PITCH;
    let towards = scene.camera.towards_camera();
    let ground = target - towards * (target.z / towards.z);
    scene.camera.centre = ground.truncate();
}

pub fn faces_camera(normal: Vec3, towards_camera: Vec3) -> bool {
    normal.dot(towards_camera) >= MIN_FACING
}

fn sun() -> Vec3 {
    Vec3::new(-0.75, 0.35, 0.55).normalize()
}

/// A glyph at a surface point, its character and brightness set by how much
/// sunlight reaches it.
pub fn lit_glyph(position: Vec3, normal: Vec3, colour: Vec3) -> Glyph {
    let light = AMBIENT + (1.0 - AMBIENT) * normal.dot(sun()).max(0.0);
    let shade = ((light * SHADES.len() as f32) as usize).min(SHADES.len() - 1);
    let brightness = 1.0 - SHADOW_DIMMING * (1.0 - light);
    Glyph::new(SHADES[shade], position, (colour * brightness).extend(1.0))
}

pub fn ground_glyphs() -> impl Iterator<Item = Glyph> {
    let cells = -GROUND_REACH..=GROUND_REACH;
    cells.clone().flat_map(move |row| {
        cells.clone().map(move |column| {
            let position = Vec2::new(column as f32, row as f32) * GROUND_SPACING;
            Glyph::new('·', position.extend(0.0), GROUND_COLOUR)
        })
    })
}

/// Glyphs are drawn in order with a depth buffer, so farther ones go first
/// and nearer ones blend over them.
pub fn push_back_to_front(scene: &mut Scene, mut glyphs: Vec<Glyph>) {
    let towards = scene.camera.towards_camera();
    let depth = |glyph: &Glyph| glyph.position.dot(towards);
    glyphs.sort_by(|first, second| depth(first).total_cmp(&depth(second)));
    for glyph in glyphs {
        scene.push(glyph);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_points_are_dense_and_shaded_points_are_not() {
        let lit = lit_glyph(Vec3::ZERO, sun(), Vec3::ONE);
        let shaded = lit_glyph(Vec3::ZERO, -sun(), Vec3::ONE);
        assert_eq!(lit.character, '@');
        assert!(
            shaded.character == ':',
            "ambient light lifts the darkest shade"
        );
        assert!(faces_camera(Vec3::Z, Vec3::Z));
        assert!(!faces_camera(-Vec3::Z, Vec3::Z));
    }
}
