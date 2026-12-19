use std::iter::once;

use bevy::camera::visibility::InheritedVisibility;
use bevy::ecs::system::SystemParam;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use bevy::render::Extract;

use super::clock::GlyphClock;
use super::draw::{GlyphRenderer, RenderFailure};
use super::parts::GlyphPart;
use super::places::Places;
use super::poses::Poses;
use super::shown_view::{FoundView, ShownView};
use crate::material::Materials;
use crate::model::MeshLibrary;
use crate::picture::{PlacedPortrait, UiPicture};
use crate::render::{
    Moment, PartShape, PlacedLight, PlacedPart, PortraitParts, ThingPart,
};
use crate::scene::{Bursts, Fields, GlyphLight, GridRole, Sky, Swarms, Wind};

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
    view: Res<'w, ShownView>,
    parts: Query<'w, 's, Part>,
    roles: Query<'w, 's, &'static GridRole>,
    children: Query<'w, 's, &'static Children>,
    lights: Query<'w, 's, (Entity, &'static GlyphLight)>,
    places: Places<'w, 's>,
    binds: Res<'w, Assets<SkinnedMeshInverseBindposes>>,
    meshes: Res<'w, MeshLibrary>,
    materials: Res<'w, Materials>,
    clock: Res<'w, GlyphClock>,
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
    let Some(found) = shown.view.found() else {
        renderer.forget_frame();
        return;
    };
    if let Err(error) = renderer.prepare(&shown.moment(found)) {
        failure.report(error);
    }
}

impl Shown<'_, '_> {
    fn moment(&self, found: FoundView) -> Moment<'_> {
        let amount = found.between;
        let around = &self.surroundings;
        let mut poses = Poses::new(&self.places, &self.binds);
        let parts = self.placed_parts(&mut poses, amount);
        let portraits = around.picture.portraits.iter();
        let portraits = portraits.map(|placed| self.portrait(&mut poses, placed));
        Moment {
            seen: found.seen,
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
            portraits: portraits.collect(),
            parts,
            skins: poses.into_skins(),
            lights: self.placed_lights(amount),
        }
    }

    fn placed_parts(&self, poses: &mut Poses, amount: f32) -> Vec<PlacedPart> {
        let visible = self
            .parts
            .iter()
            .filter(|(.., visibility)| visibility.get());
        let parts = visible.filter_map(|(entity, part, mesh, skin, _)| {
            Some(PlacedPart {
                part: thing_part(poses, entity, (part, mesh, skin))?,
                role: *self.roles.get(part.thing).ok()?,
                number: part.thing.index_u32(),
                thing: self.places.thing_between(part.thing, amount)?,
            })
        });
        parts.collect()
    }

    /// Has the parts of the thing that it names, also if they are hidden.
    fn portrait(&self, poses: &mut Poses, placed: &PlacedPortrait) -> PortraitParts {
        let thing = placed.subject.thing;
        let family = once(thing).chain(self.children.iter_descendants(thing));
        let parts = family.filter_map(|entity| {
            let (_, part, mesh, skin, _) = self.parts.get(entity).ok()?;
            let is_own = part.thing == thing;
            is_own.then(|| thing_part(poses, entity, (part, mesh, skin)))?
        });
        PortraitParts {
            placed: *placed,
            parts: parts.collect(),
        }
    }

    fn placed_lights(&self, amount: f32) -> Vec<PlacedLight> {
        let lights = self.lights.iter().map(|(entity, light)| PlacedLight {
            light: *light,
            position: self.places.in_world(entity, amount).translation.into(),
        });
        lights.collect()
    }
}

/// `None` until its skin is loaded.
fn thing_part(
    poses: &mut Poses,
    entity: Entity,
    (part, Mesh3d(mesh), skin): (&GlyphPart, &Mesh3d, Option<&SkinnedMesh>),
) -> Option<ThingPart> {
    let shape = match skin {
        Some(skin) => PartShape::Skinned(poses.skin(skin, part.thing)?),
        None => PartShape::Rigid(poses.within(entity, part.thing)),
    };
    Some(ThingPart {
        mesh: mesh.id(),
        material: part.material,
        shape,
    })
}
