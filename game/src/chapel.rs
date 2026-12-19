use engine::prelude::*;

/// Shows the chapel's name when the hero comes in.
pub struct Chapel {
    zone: ZoneId,
    /// When the hero last came in, in seconds of game time.
    entered: Option<f32>,
}

impl Chapel {
    pub fn new(zone: ZoneId) -> Self {
        Self {
            zone,
            entered: None,
        }
    }

    #[cfg(test)]
    pub fn zone(&self) -> ZoneId {
        self.zone
    }

    pub fn update(&mut self, world: &World, hero: ObjectId) {
        let entered = Crossing {
            zone: self.zone,
            object: hero,
            way: Way::In,
        };
        if world.crossings().contains(&entered) {
            self.entered = Some(world.seconds());
        }
    }

    pub fn greet(&self, now: f32, ui: &mut Ui) {
        const SHOWN_SECONDS: f32 = 4.0;
        let shown = self.entered.map(|entered| (now - entered) / SHOWN_SECONDS);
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
}
