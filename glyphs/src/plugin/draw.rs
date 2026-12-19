use std::sync::{Arc, Mutex, PoisonError};

use bevy::app::AppExit;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;
use bevy::render::view::ViewTarget;

use crate::render::{Moment, PreparedFrame, RenderError, Renderer};

/// Replaces Bevy's own passes for our camera. Nothing has to be added to it.
#[derive(Clone, Debug, Hash, PartialEq, Eq, ScheduleLabel)]
pub(super) struct GlyphGraph;

#[derive(Resource)]
pub(crate) struct GlyphRenderer {
    pub renderer: Renderer,
    prepared: Option<PreparedFrame>,
}

/// Carries the first error from the render world to the main world.
#[derive(Clone, Default, Resource)]
pub(crate) struct RenderFailure(Arc<Mutex<Option<RenderError>>>);

impl GlyphRenderer {
    pub fn new(renderer: Renderer) -> Self {
        Self {
            renderer,
            prepared: None,
        }
    }

    pub fn prepare(
        &mut self,
        moment: &Moment,
        size: [u32; 2],
    ) -> Result<(), RenderError> {
        self.prepared = None;
        if size != self.renderer.size() {
            self.renderer.resize(size);
        }
        self.prepared = Some(self.renderer.prepare(moment)?);
        Ok(())
    }

    pub fn forget_frame(&mut self) {
        self.prepared = None;
    }
}

impl RenderFailure {
    pub fn report(&self, error: RenderError) {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.get_or_insert(error);
    }

    pub fn take(&self) -> Option<RenderError> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

pub(super) fn draw_frame(
    targets: Query<&ViewTarget>,
    mut renderer: ResMut<GlyphRenderer>,
    failure: Res<RenderFailure>,
) {
    let (Some(target), Some(frame)) = (targets.iter().next(), renderer.prepared.take())
    else {
        return;
    };
    // Asking for the attachment is also what tells Bevy to present it.
    let attachment = target.out_texture_color_attachment(None);
    let (Some(attachment), Some(format)) =
        (attachment, target.out_texture_view_format())
    else {
        return;
    };
    match renderer.renderer.set_output_format(format) {
        Ok(()) => renderer.renderer.draw(&frame, attachment.view),
        Err(error) => failure.report(error),
    }
}

pub(super) fn quit_on_failure(
    failure: Res<RenderFailure>,
    mut exit: MessageWriter<AppExit>,
) {
    if let Some(error) = failure.take() {
        error!("{error}");
        exit.write(AppExit::error());
    }
}
