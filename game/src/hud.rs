use engine::prelude::*;

use crate::hero::Hero;

const HINT_SECONDS: f32 = 10.0;
/// Keeps letters readable in front of grass.
const SMOKED: Backdrop = Backdrop::Dimmed(0.2);
const BLOOD: Vec3 = vec3(0.8, 0.1, 0.07);

/// What lies over the picture all the time.
pub fn show(world: &World, hero: &Hero, ui: &mut Ui) {
    let health = Panel::hud("health")
        .fixed(Anchor::BottomLeft)
        .shifted(2, -1)
        .backdrop(SMOKED);
    ui.panel(health, |ui| {
        ui.stack(Stack::row().gap(1), |ui| {
            ui.text("HP");
            ui.meter(Meter::new(hero.health()).coloured(BLOOD).wide(20));
            ui.text(format!("{:>3.0}", hero.health() * 100.0));
        });
    });
    if world.seconds() < HINT_SECONDS {
        let hint = Panel::hud("hint")
            .fixed(Anchor::Bottom)
            .shifted(0, -1)
            .backdrop(SMOKED);
        ui.panel(hint, |ui| {
            ui.text("WASD walk  Shift run  Space jump  F strike  C character  G wind");
        });
    }
}
