//! Connects the renderer to a Bevy app.

mod app;
mod clock;
mod draw;
mod extract;
mod gpu;
mod joints;
mod models;
mod parts;
mod places;
mod poses;
mod shown_view;

use std::sync::{Mutex, PoisonError};

use bevy::camera::{Camera, Projection};
use bevy::prelude::*;
use bevy::render::camera::CameraRenderGraph;
use bevy::render::renderer::{RenderGraph, RenderGraphSystems};
use bevy::render::view::Msaa;
use bevy::render::{ExtractSchedule, RenderApp};

use crate::blender::BlenderPlugin;
use crate::level;
use crate::material::Materials;
use crate::model::MeshLibrary;
use crate::picture::UiPicture;
use crate::render::{RenderError, Renderer};
use crate::scene::{Bursts, Fields, GlyphCamera, Sky, Swarms, Wind};
pub use app::GlyphApp;
pub use clock::PreviousCamera;
pub(crate) use clock::{GlyphClock, ShownMoment};
use draw::{GlyphGraph, draw_frame, quit_on_failure};
pub(crate) use draw::{GlyphRenderer, RenderFailure};
pub use gpu::GlyphGpu;
pub use joints::{JointError, Joints};
pub(crate) use models::Drawn;
pub use models::GlyphModel;
use models::{MaterialsOfMeshes, forget_materials, spawn_models};
pub(crate) use parts::Sources;
pub use parts::{GlyphMaterial, PartError, Undrawable, material_name};
use parts::{find_parts, forget_meshes};
pub(crate) use places::Places;
pub use shown_view::ShownView;
use shown_view::find_view;

#[derive(Clone, Debug, Hash, PartialEq, Eq, SystemSet)]
pub enum GlyphSystems {
    /// Works out `ShownView`, in `Last`.
    FindView,
}

/// Draws everything that has a `GridRole` as text. Add it after `DefaultPlugins`, whose
/// `RenderPlugin` has to come from the same `GlyphGpu`.
pub struct GlyphPlugin {
    /// Moves into the render world when the plugin is built.
    renderer: Mutex<Option<Renderer>>,
}

impl GlyphPlugin {
    pub fn new(gpu: &GlyphGpu) -> Result<Self, RenderError> {
        // The first frame in a window brings its own format and size.
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let renderer = Renderer::new(gpu.gpu(), format, [1, 1])?;
        Ok(Self {
            renderer: Mutex::new(Some(renderer)),
        })
    }
}

impl Plugin for GlyphPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((BlenderPlugin, level::plugin));
        add_resources(app);
        add_camera_parts(app);
        app.add_systems(First, clock::forget_shown_fields)
            .add_systems(
                FixedFirst,
                (clock::remember_places, clock::advance_clock).chain(),
            )
            .add_systems(Update, (spawn_models, forget_materials, quit_on_failure))
            .add_systems(PostUpdate, (find_parts, forget_meshes).chain())
            .add_systems(
                Last,
                (
                    clock::mark_fields_shown,
                    find_view.in_set(GlyphSystems::FindView),
                ),
            );
        let taken = self.renderer.lock().map(|mut held| held.take());
        let renderer =
            taken.unwrap_or_else(|held| PoisonError::into_inner(held).take());
        let failure = app.world().resource::<RenderFailure>().clone();
        let (Some(renderer), Some(render_app)) =
            (renderer, app.get_sub_app_mut(RenderApp))
        else {
            error!("glyphs need a `RenderPlugin`, so nothing is drawn");
            return;
        };
        render_app
            .insert_resource(GlyphRenderer::new(renderer))
            .insert_resource(failure)
            .add_systems(ExtractSchedule, extract::extract_moment)
            .add_systems(RenderGraph, draw_frame.in_set(RenderGraphSystems::Render));
    }
}

fn add_resources(app: &mut App) {
    app.init_resource::<Materials>()
        .init_resource::<Swarms>()
        .init_resource::<Bursts>()
        .init_resource::<Fields>()
        .init_resource::<Sky>()
        .init_resource::<Wind>()
        .init_resource::<UiPicture>()
        .init_resource::<MeshLibrary>()
        .init_resource::<MaterialsOfMeshes>()
        .init_resource::<GlyphClock>()
        .init_resource::<ShownMoment>()
        .init_resource::<ShownView>()
        .init_resource::<RenderFailure>();
}

/// Bevy only gives and presents a picture to draw into if one of its own cameras
/// targets it.
fn add_camera_parts(app: &mut App) {
    app.register_required_components::<GlyphCamera, PreviousCamera>()
        .register_required_components::<GlyphCamera, Projection>()
        .register_required_components_with::<GlyphCamera, Camera>(|| Camera {
            clear_color: ClearColorConfig::None,
            ..default()
        })
        .register_required_components_with::<GlyphCamera, Msaa>(|| Msaa::Off)
        .register_required_components_with::<GlyphCamera, CameraRenderGraph>(|| {
            CameraRenderGraph::new(GlyphGraph)
        });
}
