use bevy::prelude::*;
use glyphs::prelude::*;
use glyphs_physics::{Crossing, Way};
use glyphs_ui::prelude::*;

use super::show_curtain;
use crate::hero::Hero;

/// A zone that shows the chapel's name when the hero comes in.
#[derive(Component, Default)]
pub struct Chapel {
    /// When the hero last came in, in seconds of game time.
    entered: Option<f32>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(FixedUpdate, notice)
        .add_systems(Update, greet.before(show_curtain));
}

fn notice(
    mut crossings: MessageReader<Crossing>,
    mut chapels: Query<&mut Chapel>,
    hero: Single<Entity, With<Hero>>,
    time: Res<Time>,
) {
    let entered = crossings
        .read()
        .filter(|it| it.thing == *hero && it.way == Way::In);
    for crossing in entered {
        if let Ok(mut chapel) = chapels.get_mut(crossing.zone) {
            chapel.entered = Some(time.elapsed_secs());
        }
    }
}

fn greet(chapel: Single<&Chapel>, time: Res<Time<Fixed>>, mut ui: Ui) {
    const SHOWN_SECONDS: f32 = 4.0;
    let now = time.elapsed_secs();
    let shown = chapel
        .entered
        .map(|entered| (now - entered) / SHOWN_SECONDS);
    let Some(share) = shown.filter(|share| *share < 1.0) else {
        return;
    };
    // Comes up fast and fades slowly.
    let strength = (share * 8.0).min(1.0) * (1.0 - share);
    let ink = Ink::new(vec3(1.0, 0.85, 0.6) * strength).glowing(0.4);
    let panel = Panel::hud("chapel")
        .fixed(Anchor::Top)
        .shifted(0, 6)
        .letters(CellSize::Large);
    ui.panel(panel, |ui| {
        ui.text(Text::new("T H E   C H A P E L").ink(ink))
    });
}
