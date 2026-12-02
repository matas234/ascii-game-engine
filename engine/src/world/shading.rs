use std::f32::consts::PI;

use crate::{Glyph, Scene};
use glam::{Quat, Vec2, Vec3, Vec4};

use crate::world::material::{Material, Sample};
use crate::world::model::Vertex;
use crate::world::occlusion::{DepthMap, ViewAxes};
use crate::world::scatter::SurfacePoint;

// A fixed top-down view, tilted to look north from the south.
pub const PITCH: f32 = 50.0 * PI / 180.0;
// Light that reaches the side facing away from the sun.
const AMBIENT: f32 = 0.12;
// Points this close to edge-on are skipped. They bunch up at the outline,
// where their glyphs would pile on top of each other.
const MIN_FACING: f32 = 0.2;
// The share of sunlight on the far face of a thin sheet that shows through.
const SHOW_THROUGH: f32 = 0.7;
// How far behind the nearest surface a point may be and still show.
const DEPTH_BIAS: f32 = 0.3;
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

/// Where a model stands and which way it faces.
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub rotation: Quat,
    pub offset: Vec3,
}

impl Placement {
    /// Turned `angle` radians around the vertical axis, standing at `offset`.
    pub fn turned(angle: f32, offset: Vec3) -> Self {
        Self {
            rotation: Quat::from_rotation_z(angle),
            offset,
        }
    }

    pub fn apply(&self, point: Vec3) -> Vec3 {
        self.rotation * point + self.offset
    }
}

/// Triangles where the placement puts them.
pub fn placed_triangles(
    triangles: &[[Vertex; 3]],
    placement: Placement,
) -> Vec<[Vec3; 3]> {
    let place = |vertex: Vertex| placement.apply(vertex.position);
    triangles
        .iter()
        .map(|triangle| triangle.map(place))
        .collect()
}

/// The points where the placement puts them.
pub fn placed_points(
    points: &[SurfacePoint],
    placement: Placement,
) -> Vec<SurfacePoint> {
    points
        .iter()
        .map(|point| SurfacePoint {
            position: placement.apply(point.position),
            normal: placement.rotation * point.normal,
            ..*point
        })
        .collect()
}

/// What every point drawn this frame shares: how the camera sees it, what
/// hides it and the time.
pub struct View<'a> {
    pub axes: ViewAxes,
    pub depth: Option<&'a DepthMap>,
    pub time: f32,
    pub character_width: f32,
    /// Where the things that push grass aside and the like stand.
    pub actors: &'a [Vec3],
}

/// Glyphs for surface points placed in the world, skipping points that face
/// away, that the depth map hides, or that the material leaves empty.
pub fn point_glyphs<'a>(
    points: &'a [SurfacePoint],
    placement: Placement,
    view: &'a View,
    material: &'a dyn Material,
) -> impl Iterator<Item = Glyph> + 'a {
    points.iter().filter_map(move |point| {
        let mut sample = sample(point, placement, view);
        let towards = view.axes.towards();
        if material.two_sided() {
            if sample.normal.dot(towards) < 0.0 {
                sample.normal = -sample.normal;
            }
            let through = light_at(-sample.normal) * SHOW_THROUGH;
            sample.light = light_at(sample.normal).max(through);
        }
        let facing = sample.normal.dot(towards) >= MIN_FACING;
        let covered = view
            .depth
            .is_some_and(|depth| !depth.is_visible(sample.position, DEPTH_BIAS));
        if !facing || covered {
            return None;
        }
        material.glyph(&sample)
    })
}

fn sample<'a>(
    point: &SurfacePoint,
    placement: Placement,
    view: &View<'a>,
) -> Sample<'a> {
    let normal = placement.rotation * point.normal;
    Sample {
        position: placement.apply(point.position),
        normal,
        uv: point.uv,
        colour: point.colour,
        light: light_at(normal),
        time: view.time,
        axes: view.axes,
        turn: placement.rotation,
        character_width: view.character_width,
        actors: view.actors,
    }
}

pub fn sun() -> Vec3 {
    Vec3::new(-0.75, 0.35, 0.55).normalize()
}

/// Sunlight on a surface facing along `normal`, ambient included: 0 to 1.
pub fn light_at(normal: Vec3) -> f32 {
    AMBIENT + (1.0 - AMBIENT) * normal.dot(sun()).max(0.0)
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
    use crate::Camera;

    use super::*;
    use crate::world::material::Shaded;
    use crate::world::scatter::Anchor;

    fn point(normal: Vec3) -> SurfacePoint {
        SurfacePoint {
            position: Vec3::ZERO,
            normal,
            uv: Vec2::ZERO,
            colour: Vec3::ONE,
            anchor: Anchor::default(),
        }
    }

    #[test]
    fn sunlit_surfaces_get_more_light_than_shadowed_ones() {
        assert!((light_at(sun()) - 1.0).abs() < 1e-6);
        assert_eq!(light_at(-sun()), AMBIENT);
    }

    #[test]
    fn points_facing_away_from_the_camera_are_skipped() {
        let view = View {
            axes: ViewAxes::of(&Camera::default()),
            depth: None,
            time: 0.0,
            character_width: 0.5,
            actors: &[],
        };
        let points = [point(Vec3::Z), point(-Vec3::Z)];
        let placement = Placement::turned(0.0, Vec3::new(1.0, 2.0, 3.0));
        let glyphs: Vec<Glyph> =
            point_glyphs(&points, placement, &view, &Shaded).collect();
        assert_eq!(glyphs.len(), 1);
        assert_eq!(glyphs[0].position, Vec3::new(1.0, 2.0, 3.0));
    }
}
