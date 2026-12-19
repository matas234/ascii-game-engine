//! Things shown on their own in panels. A portrait is drawn by the same passes as the
//! world: its thing is moved, turned and scaled so that the world's camera sees it
//! where the panel is, the way the panel wants to show it.

use std::f32::consts::FRAC_PI_2;

use glam::{Affine3A, IVec2, Mat3, Quat, Vec2, Vec3, ivec2};

use super::{FrameScene, PortraitDraws, Spot, Stock};
use crate::model::MeshLibrary;
use crate::picture::{Rect, Subject};
use crate::render::glyph_grid::GridView;
use crate::render::moment::{PartShape, PortraitParts, ThingPart};
use crate::scene::{GlyphCamera, GridRole, View, ViewAxes};

/// The share of a portrait that its thing fills.
const FILLED: f32 = 0.92;
/// Portraits are numbered after any thing that a world has room for.
const FIRST_NUMBER: u32 = 1 << 29;

/// The box around a thing at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Extent {
    low: Vec3,
    high: Vec3,
}

impl FrameScene {
    pub(super) fn add_portraits(
        &mut self,
        portraits: &[PortraitParts],
        stock: &Stock,
        seen: &GridView,
    ) {
        for (number, portrait) in (FIRST_NUMBER..).zip(portraits) {
            self.add_portrait(portrait, number, stock, seen);
        }
    }

    fn add_portrait(
        &mut self,
        PortraitParts { placed, parts }: &PortraitParts,
        number: u32,
        stock: &Stock,
        seen: &GridView,
    ) {
        let corner = seen.corner.as_ivec2();
        let area = placed.area.shifted(corner);
        let visible = placed.visible.shifted(corner).overlap(&whole(&seen.view));
        let Some(extent) = Extent::of(parts, stock.meshes) else {
            return;
        };
        if visible.is_empty() {
            return;
        }
        let middle = (area.low + area.high).as_vec2() / 2.0;
        let focus = seen.view.local(seen.camera.focus);
        let origin = seen.view.local_under(middle, focus);
        let metre = fitting_zoom(&placed.subject, extent.size(), area.size().as_vec2())
            / seen.view.pixels_per_metre;
        let spot = Spot {
            place: Affine3A::from_scale_rotation_translation(
                Vec3::splat(metre),
                facing(&placed.subject, &seen.view),
                origin,
            ) * Affine3A::from_translation(-extent.middle()),
            role: GridRole::Actor,
            number,
        };
        let ready = parts.iter().filter_map(|part| stock.ready(part, spot));
        let draws = ready.map(|part| {
            let draw = self.add_item(&part, &part.matrix, area.low.into(), 0);
            self.items[draw.item as usize].portrait_metre = metre;
            draw
        });
        let parts = draws.collect();
        let area = visible;
        self.draws.portraits.push(PortraitDraws { area, parts });
    }
}

impl Extent {
    /// What a joint carries moves with it, and would make the portrait breathe. So if
    /// anything is skinned, only that counts.
    fn of(parts: &[ThingPart], meshes: &MeshLibrary) -> Option<Self> {
        let is_skinned =
            |part: &&ThingPart| matches!(part.shape, PartShape::Skinned(_));
        let around = |part: &ThingPart| {
            let bounds = meshes.get(part.mesh)?.bounds;
            Some(Self::around(&part.shape, bounds.centre, bounds.size))
        };
        let skinned = parts.iter().filter(is_skinned).filter_map(around);
        let rigid = parts.iter().filter_map(around);
        skinned
            .reduce(Self::with)
            .or_else(|| rigid.reduce(Self::with))
    }

    fn around(shape: &PartShape, centre: Vec3, size: Vec3) -> Self {
        let from_mesh = match shape {
            PartShape::Rigid(from_mesh) => *from_mesh,
            PartShape::Skinned(_) => Affine3A::IDENTITY,
        };
        let centre = from_mesh.transform_point3(centre);
        let half = from_mesh.matrix3.abs() * (size / 2.0);
        Self {
            low: centre - half,
            high: centre + half,
        }
    }

    fn with(self, other: Self) -> Self {
        Self {
            low: self.low.min(other.low),
            high: self.high.max(other.high),
        }
    }

    fn size(&self) -> Vec3 {
        self.high - self.low
    }

    fn middle(&self) -> Vec3 {
        (self.low + self.high) / 2.0
    }
}

fn whole(view: &View) -> Rect {
    let [width, height] = view.size;
    Rect::at(IVec2::ZERO, ivec2(width as i32, height as i32))
}

/// Turns a thing so that the world's camera sees it as the portrait wants.
fn facing(subject: &Subject, view: &View) -> Quat {
    let camera = GlyphCamera {
        yaw: FRAC_PI_2,
        pitch: subject.pitch,
        ..GlyphCamera::default()
    };
    let turned = basis(&view.axes) * basis(&camera.axes()).transpose();
    Quat::from_mat3(&turned) * Quat::from_rotation_z(subject.turn)
}

fn basis(axes: &ViewAxes) -> Mat3 {
    Mat3::from_cols(axes.right, axes.up, -axes.forward)
}

/// Pixels to a metre at which a box of this size fits, however it is turned.
fn fitting_zoom(subject: &Subject, size: Vec3, room: Vec2) -> f32 {
    let (sine, cosine) = subject.pitch.sin_cos();
    let across = size.truncate().length();
    let seen = Vec2::new(across, size.z * cosine.abs() + across * sine.abs());
    (room / seen.max(Vec2::splat(1e-3))).min_element() * FILLED * subject.zoom
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_part_takes_up_a_turned_box() {
        let turn = Affine3A::from_rotation_z(FRAC_PI_2);
        let place = Affine3A::from_translation(Vec3::X) * turn;
        let shape = PartShape::Rigid(place);
        let extent = Extent::around(&shape, Vec3::Z, Vec3::new(4.0, 2.0, 1.0));
        assert!(extent.middle().distance(Vec3::new(1.0, 0.0, 1.0)) < 1e-5);
        assert!(extent.size().distance(Vec3::new(2.0, 4.0, 1.0)) < 1e-5);
    }
}
