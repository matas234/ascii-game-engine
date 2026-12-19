use bevy::prelude::*;
use glyphs_ui::prelude::*;

use crate::hero::{Health, Hero};
use crate::journey::show_curtain;

const HINT_SECONDS: f32 = 10.0;
/// Keeps letters readable in front of grass.
const SMOKED: Backdrop = Backdrop::Dimmed(0.2);
pub const BLOOD: Vec3 = vec3(0.8, 0.1, 0.07);

/// Adds what lies over the picture all the time.
pub fn plugin(app: &mut App) {
    let panels = (show_health, show_hint).chain().after(show_curtain);
    app.add_systems(Update, panels);
}

fn show_health(health: Single<&Health, With<Hero>>, mut ui: Ui) {
    let share = health.0;
    let panel = Panel::hud("health")
        .fixed(Anchor::BottomLeft)
        .shifted(2, -1)
        .backdrop(SMOKED);
    ui.panel(panel, |ui| {
        ui.stack(Stack::row().gap(1), |ui| {
            ui.text("HP");
            ui.meter(Meter::new(share).coloured(BLOOD).wide(20));
            ui.text(format!("{:>3.0}", share * 100.0));
        });
    });
}

fn show_hint(time: Res<Time<Fixed>>, mut ui: Ui) {
    if time.elapsed_secs() >= HINT_SECONDS {
        return;
    }
    let panel = Panel::hud("hint")
        .fixed(Anchor::Bottom)
        .shifted(0, -1)
        .backdrop(SMOKED);
    ui.panel(panel, |ui| {
        ui.text("WASD walk  Shift run  Space jump  F strike  C character  G wind");
    });
}
