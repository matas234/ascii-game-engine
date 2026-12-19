use engine::prelude::*;

use crate::error::DemoError;
use crate::grounds::Bending;
use crate::place::Place;

const FADE_SECONDS: f32 = 0.35;

/// The way through a door. The picture goes dark while the place behind it loads.
#[derive(Default)]
pub struct Journey {
    next: Loading<Arrival>,
    /// `None` once the picture is as bright as ever.
    curtain: Option<Curtain>,
}

/// A place and its level, unless that could not be filled.
pub type Arrival = (Place, Result<Level, DemoError>);

struct Curtain {
    leads_to: Place,
    /// From 0 to 1.
    darkness: f32,
}

impl Journey {
    pub fn begin(&mut self, to: Place, bending: Bending) {
        self.next = Loading::start(move || (to, to.level(bending)));
        let curtain = self.curtain.as_ref();
        self.curtain = Some(Curtain {
            leads_to: to,
            darkness: curtain.map_or(0.0, |curtain| curtain.darkness),
        });
    }

    /// Whether the hero is in the doorway, between two places.
    pub fn is_under_way(&self) -> bool {
        self.next.is_busy()
    }

    /// The end of the journey, once the picture is dark and the place has loaded.
    pub fn arrive(&mut self, seconds: f32) -> Option<Arrival> {
        let step = seconds / FADE_SECONDS;
        let curtain = self.curtain.as_mut()?;
        if self.next.is_busy() {
            curtain.darkness = (curtain.darkness + step).min(1.0);
            return (curtain.darkness >= 1.0).then(|| self.next.take())?;
        }
        curtain.darkness -= step;
        self.curtain.take_if(|curtain| curtain.darkness <= 0.0);
        None
    }

    pub fn show(&self, ui: &mut Ui) {
        let Some(Curtain { leads_to, darkness }) = self.curtain else {
            return;
        };
        let dark = Panel::hud("curtain")
            .wide(Length::FILL)
            .high(Length::FILL)
            .backdrop(Backdrop::Dimmed(1.0 - darkness));
        ui.panel(dark, |_| {});
        let ink = Ink::new(vec3(1.0, 0.85, 0.6) * darkness * 0.6);
        let name = Panel::hud("leads to").fixed(Anchor::Middle).shifted(0, 8);
        ui.panel(name, |ui| ui.text(Text::new(leads_to.name()).ink(ink)));
    }
}
