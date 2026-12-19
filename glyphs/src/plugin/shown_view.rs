use bevy::prelude::*;

use super::clock::{PreviousCamera, ShownMoment};
use crate::render::{GlyphGrid, GridView};
use crate::scene::{GlyphCamera, View};

/// What this frame shows, down to the pixel. It is worked out in `Last`, in
/// `GlyphSystems::FindView`. Use it to put something over a point in the world.
#[derive(Default, Resource)]
pub struct ShownView {
    grid: GlyphGrid,
    found: Option<FoundView>,
}

#[derive(Clone, Copy)]
pub(crate) struct FoundView {
    pub seen: GridView,
    /// How far the frame is between the last two fixed updates, 0 to 1.
    pub between: f32,
}

impl ShownView {
    /// `None` while there is no camera or nothing to draw into.
    pub fn screen(&self) -> Option<&View> {
        self.found.as_ref().map(|found| &found.seen.screen)
    }

    /// How far the frame is between the last two fixed updates, 0 to 1. Things glide
    /// from where they were to where they are.
    pub fn between(&self) -> f32 {
        self.found.map_or(1.0, |found| found.between)
    }

    pub(super) fn found(&self) -> Option<FoundView> {
        self.found
    }
}

pub(super) fn find_view(
    cameras: Query<(&GlyphCamera, &PreviousCamera, &Camera)>,
    time: Res<Time<Fixed>>,
    moment: Res<ShownMoment>,
    mut shown: ResMut<ShownView>,
) {
    let between = moment.amount(&time);
    let active = cameras.iter().find(|(.., camera)| camera.is_active);
    let found = active.and_then(|(goal, previous, camera)| {
        let size = camera.physical_target_size()?;
        let camera = previous.gliding_to(goal, between);
        (size.min_element() > 0).then_some((camera, size.to_array()))
    });
    shown.found = found.map(|(camera, size)| FoundView {
        seen: shown.grid.view(&camera, size),
        between,
    });
}
