use bevy::camera::visibility::InheritedVisibility;
use bevy::ecs::system::SystemParam;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use bevy::render::Extract;
use glam::Affine3A;

use super::clock::{GlyphClock, PreviousCamera, ShownMoment};
use super::draw::{GlyphRenderer, RenderFailure};
use super::parts::GlyphPart;
use super::places::Places;
use crate::material::Materials;
use crate::model::MeshLibrary;
use crate::picture::UiPicture;
use crate::render::{Moment, PartShape, PlacedLight, PlacedPart};
use crate::scene::{
    Bursts, Fields, GlyphCamera, GlyphLight, GridRole, Sky, Swarms, Wind,
};

type Part = (
    Entity,
    &'static GlyphPart,
    &'static Mesh3d,
    Option<&'static SkinnedMesh>,
    &'static InheritedVisibility,
);

/// What a frame shows, read straight from the main world. Copying every entity into
/// the render world first would cost time for nothing.
#[derive(SystemParam)]
pub(super) struct Shown<'w, 's> {
    cameras: Query<
        'w,
        's,
        (
            &'static GlyphCamera,
            &'static PreviousCamera,
            &'static Camera,
        ),
    >,
    parts: Query<'w, 's, Part>,
    roles: Query<'w, 's, &'static GridRole>,
    lights: Query<'w, 's, (Entity, &'static GlyphLight)>,
    places: Places<'w, 's>,
    binds: Res<'w, Assets<SkinnedMeshInverseBindposes>>,
    meshes: Res<'w, MeshLibrary>,
    materials: Res<'w, Materials>,
    time: Res<'w, Time<Fixed>>,
    clock: Res<'w, GlyphClock>,
    moment: Res<'w, ShownMoment>,
    surroundings: Surroundings<'w>,
}

#[derive(SystemParam)]
pub(super) struct Surroundings<'w> {
    sky: Res<'w, Sky>,
    wind: Res<'w, Wind>,
    swarms: Res<'w, Swarms>,
    bursts: Res<'w, Bursts>,
    fields: Res<'w, Fields>,
    picture: Res<'w, UiPicture>,
}

pub(super) fn extract_moment(
    shown: Extract<Shown<'static, 'static>>,
    mut renderer: ResMut<GlyphRenderer>,
    failure: Res<RenderFailure>,
) {
    let seen = shown.cameras.iter().find(|(.., camera)| camera.is_active);
    let size = seen.and_then(|(.., camera)| camera.physical_target_size());
    let (Some((camera, previous, _)), Some(size)) = (seen, size) else {
        renderer.forget_frame();
        return;
    };
    if size.min_element() == 0 {
        renderer.forget_frame();
        return;
    }
    let amount = shown.moment.amount(&shown.time);
    let moment = shown.moment_at(previous.gliding_to(camera, amount), amount);
    if let Err(error) = renderer.prepare(&moment, size.to_array()) {
        failure.report(error);
    }
}

impl Shown<'_, '_> {
    fn moment_at(&self, camera: GlyphCamera, amount: f32) -> Moment<'_> {
        let around = &self.surroundings;
        Moment {
            camera,
            seconds: self.clock.seconds_between(amount),
            gust_drift: self.clock.gust_drift_between(&around.wind, amount),
            sky: &around.sky,
            wind: &around.wind,
            swarms: &around.swarms,
            bursts: &around.bursts,
            fields: &around.fields,
            picture: &around.picture,
            materials: &self.materials,
            meshes: &self.meshes,
            parts: self.placed_parts(amount),
            lights: self.placed_lights(amount),
        }
    }

    fn placed_parts(&self, amount: f32) -> Vec<PlacedPart> {
        let visible = self
            .parts
            .iter()
            .filter(|(.., visibility)| visibility.get());
        visible
            .filter_map(|(entity, part, Mesh3d(mesh), skin, _)| {
                let shape = match skin {
                    Some(skin) => PartShape::Skinned(self.joints(skin, part.thing)?),
                    None => PartShape::Rigid(self.places.within(entity, part.thing)),
                };
                Some(PlacedPart {
                    mesh: mesh.id(),
                    material: part.material,
                    role: *self.roles.get(part.thing).ok()?,
                    number: part.thing.index_u32(),
                    thing: self.places.thing_between(part.thing, amount)?,
                    shape,
                })
            })
            .collect()
    }

    /// What to move the vertices of each joint by. `None` until the skin is loaded.
    fn joints(&self, skin: &SkinnedMesh, thing: Entity) -> Option<Vec<Affine3A>> {
        let binds = self.binds.get(&skin.inverse_bindposes)?;
        let joints = skin.joints.iter().zip(binds.iter());
        let matrices = joints.map(|(&joint, bind)| {
            self.places.within(joint, thing) * Affine3A::from_mat4(*bind)
        });
        Some(matrices.collect())
    }

    fn placed_lights(&self, amount: f32) -> Vec<PlacedLight> {
        let lights = self.lights.iter().map(|(entity, light)| PlacedLight {
            light: *light,
            position: self.places.in_world(entity, amount).translation.into(),
        });
        lights.collect()
    }
}
