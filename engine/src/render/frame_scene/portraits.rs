//! Objects shown on their own in panels. A portrait is drawn by the same passes as the
//! world: its object is moved, turned and scaled so that the world's camera sees it
//! where the panel is, the way the panel wants to show it.

use std::f32::consts::FRAC_PI_2;

use glam::{Affine3A, IVec2, Mat3, Quat, Vec2, Vec3, ivec2};

use super::{FrameScene, Placed, PortraitDraws};
use crate::render::frame_layout::{MaterialRecord, NO_JOINTS};
use crate::render::texture_pool::TexturePool;
use crate::scene::{Camera, Role, StoredModel, View, ViewAxes, World};
use crate::ui::{PlacedPortrait, Portrait, Rect};

/// The share of a portrait that its object fills.
const FILLED: f32 = 0.92;
/// Portraits are numbered after any object that a world has room for.
const FIRST_NUMBER: u32 = 1 << 29;

impl FrameScene {
    /// `corner` is the screen's top left corner in the picture.
    pub fn add_portraits(
        &mut self,
        world: &World,
        textures: &TexturePool,
        portraits: &[PlacedPortrait],
        corner: Vec2,
        between: f32,
    ) {
        if portraits.is_empty() {
            return;
        }
        let first_material = self.materials.len() as u32;
        self.add_full_size_materials(world);
        for (number, placed) in (FIRST_NUMBER..).zip(portraits) {
            let picture = Rect::at(IVec2::ZERO, size_of(&self.view));
            let moved = |area: Rect| Rect {
                low: area.low + corner.as_ivec2(),
                high: area.high + corner.as_ivec2(),
            };
            let area = moved(placed.area);
            let visible = moved(placed.visible).overlap(&picture);
            if visible.is_empty() {
                continue;
            }
            let portrait = (&placed.portrait, area, number);
            let placed = self.place_portrait(world, textures, portrait, between);
            let Some(object) = placed else { continue };
            self.add_portrait(&object, area.low, visible, first_material);
        }
    }

    /// Glyphs shrink when the world's camera zooms out, but not those of portraits.
    fn add_full_size_materials(&mut self, world: &World) {
        let looks = world.materials.iter().map(|stored| stored.look());
        let full: Vec<MaterialRecord> = looks
            .zip(&self.materials)
            .map(|(look, record)| MaterialRecord {
                cell: look.size.pixels(),
                size: look.size.index() as u32,
                ..*record
            })
            .collect();
        self.materials.extend(full);
    }

    fn place_portrait<'a>(
        &mut self,
        world: &'a World,
        textures: &'a TexturePool,
        (portrait, area, number): (&Portrait, Rect, u32),
        between: f32,
    ) -> Option<Placed<'a>> {
        let object = world.object(portrait.object)?;
        let stored = world.models().get(object.model)?;
        let middle = (area.low + area.high).as_vec2() / 2.0;
        let focus = self.view.local(self.camera.focus);
        let origin = self.view.local_under(middle, focus);
        let first_joint = match stored.model.rig() {
            Some(rig) => self.add_joints(rig, &object.pose(rig, between)),
            None => NO_JOINTS,
        };
        Some(Placed {
            stored,
            textures,
            matrix: portrait_matrix(portrait, stored, &self.view, area, origin),
            origin,
            role: Role::Actor,
            number,
            first_joint,
        })
    }

    fn add_portrait(
        &mut self,
        object: &Placed,
        grid: IVec2,
        visible: Rect,
        first_material: u32,
    ) {
        let first_item = self.items.len();
        let parts = (0..object.stored.materials.len())
            .map(|part| self.add_item(object, part, &object.matrix, grid.into(), 0))
            .collect();
        for item in &mut self.items[first_item..] {
            item.material += first_material;
            item.portrait_metre = object.matrix.x_axis.length();
        }
        self.draws.portraits.push(PortraitDraws {
            area: visible,
            parts,
        });
    }
}

fn size_of(view: &View) -> IVec2 {
    let [width, height] = view.size;
    ivec2(width as i32, height as i32)
}

/// From the model to where the world's camera sees it in the middle of `area`.
fn portrait_matrix(
    portrait: &Portrait,
    stored: &StoredModel,
    view: &View,
    area: Rect,
    middle: Vec3,
) -> Affine3A {
    let camera = Camera {
        yaw: FRAC_PI_2,
        pitch: portrait.pitch,
        ..Camera::default()
    };
    let turned = basis(&view.axes) * basis(&camera.axes()).transpose();
    let size =
        fitting_zoom(portrait, stored.model.bounds().size, area.size().as_vec2());
    let scale = Vec3::splat(size / view.pixels_per_metre);
    Affine3A::from_scale_rotation_translation(scale, Quat::from_mat3(&turned), middle)
        * Affine3A::from_rotation_z(portrait.turn)
        * Affine3A::from_translation(-stored.model.bounds().centre)
}

fn basis(axes: &ViewAxes) -> Mat3 {
    Mat3::from_cols(axes.right, axes.up, -axes.forward)
}

/// Pixels to a metre at which a box of this size fits, however it is turned.
fn fitting_zoom(portrait: &Portrait, size: Vec3, room: Vec2) -> f32 {
    let (sine, cosine) = portrait.pitch.sin_cos();
    let across = size.truncate().length();
    let seen = Vec2::new(across, size.z * cosine.abs() + across * sine.abs());
    (room / seen.max(Vec2::splat(1e-3))).min_element() * FILLED * portrait.zoom
}
