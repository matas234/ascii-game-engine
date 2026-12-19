use bevy::prelude::*;

use crate::scene::{Bursts, Fields, GlyphCamera, GustDrift, PreviousTransform, Wind};

/// The camera before the last fixed update. Frames glide from there. Set it to `None`
/// to move the camera at once.
#[derive(Clone, Component, Copy, Debug, Default, PartialEq)]
pub struct PreviousCamera(pub Option<GlyphCamera>);

/// Game time, as the fixed updates count it.
#[derive(Clone, Copy, Debug, Default, Resource)]
pub(crate) struct GlyphClock {
    seconds: f32,
    tick_seconds: f32,
    gust_drift: GustDrift,
}

/// Which moment between the last two fixed updates a frame shows.
#[derive(Clone, Copy, Debug, Default, Resource)]
pub(crate) enum ShownMoment {
    #[default]
    Now,
    /// From 0 to 1.
    Between(f32),
}

impl PreviousCamera {
    pub(crate) fn gliding_to(&self, goal: &GlyphCamera, amount: f32) -> GlyphCamera {
        self.0.unwrap_or(*goal).gliding_to(goal, amount)
    }
}

impl GlyphClock {
    pub fn seconds_between(&self, amount: f32) -> f32 {
        self.seconds + self.tick_seconds * (amount - 1.0)
    }

    pub fn gust_drift_between(&self, wind: &Wind, amount: f32) -> GustDrift {
        let seconds = self.tick_seconds * (amount - 1.0);
        self.gust_drift.after(wind, seconds)
    }
}

impl ShownMoment {
    pub fn amount(self, time: &Time<Fixed>) -> f32 {
        match self {
            Self::Now => time.overstep_fraction(),
            Self::Between(amount) => amount,
        }
    }
}

pub(super) fn remember_places(
    mut things: Query<(&Transform, &mut PreviousTransform)>,
    mut cameras: Query<(&GlyphCamera, &mut PreviousCamera)>,
) {
    things
        .iter_mut()
        .for_each(|(transform, mut previous)| previous.0 = Some(*transform));
    cameras
        .iter_mut()
        .for_each(|(camera, mut previous)| previous.0 = Some(*camera));
}

pub(super) fn advance_clock(
    time: Res<Time<Fixed>>,
    wind: Res<Wind>,
    mut clock: ResMut<GlyphClock>,
    mut fields: ResMut<Fields>,
    mut bursts: ResMut<Bursts>,
) {
    let tick_seconds = time.delta_secs();
    clock.seconds += tick_seconds;
    clock.tick_seconds = tick_seconds;
    clock.gust_drift = clock.gust_drift.after(&wind, tick_seconds);
    fields.begin_tick();
    bursts.begin_tick(clock.seconds, tick_seconds);
}

pub(super) fn mark_fields_shown(mut fields: ResMut<Fields>) {
    fields.mark_shown();
}

pub(super) fn forget_shown_fields(mut fields: ResMut<Fields>) {
    fields.forget_shown();
}
