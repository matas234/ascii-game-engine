use bevy::prelude::*;
use glyphs_ui::prelude::*;

use super::{Journey, Place};

const FADE_SECONDS: f32 = 0.35;

/// Darkens the picture while the next place loads.
#[derive(Resource)]
pub struct Curtain {
    pub leads_to: Place,
    /// From 0 to 1.
    darkness: f32,
}

impl Curtain {
    pub fn drawn_before(leads_to: Place) -> Self {
        Self {
            leads_to,
            darkness: 1.0,
        }
    }

    pub fn is_drawn(&self) -> bool {
        self.darkness >= 1.0
    }
}

pub fn move_curtain(
    journey: Res<Journey>,
    time: Res<Time>,
    mut curtain: ResMut<Curtain>,
) {
    let step = time.delta_secs() / FADE_SECONDS;
    let change = if journey.is_under_way() { step } else { -step };
    curtain.darkness = (curtain.darkness + change).clamp(0.0, 1.0);
}

pub fn show_curtain(curtain: Res<Curtain>, mut ui: Ui) {
    let Curtain { leads_to, darkness } = *curtain;
    if darkness <= 0.0 {
        return;
    }
    let dark = Panel::hud("curtain")
        .wide(Length::FILL)
        .high(Length::FILL)
        .backdrop(Backdrop::Dimmed(1.0 - darkness));
    ui.panel(dark, |_| {});
    let ink = Ink::new(vec3(1.0, 0.85, 0.6) * darkness * 0.6);
    let name = Panel::hud("leads to").fixed(Anchor::Middle).shifted(0, 8);
    ui.panel(name, |ui| ui.text(Text::new(leads_to.name()).ink(ink)));
}
