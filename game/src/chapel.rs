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

    pub fn greet(&self, now: f32, overlay: &mut Overlay) {
        const SHOWN_SECONDS: f32 = 4.0;
        let shown = self.entered.map(|entered| (now - entered) / SHOWN_SECONDS);
        let Some(share) = shown.filter(|share| *share < 1.0) else {
            return;
        };
        // Comes up fast and fades slowly.
        let strength = (share * 8.0).min(1.0) * (1.0 - share);
        let middle = overlay.size() * vec2(0.5, 0.2);
        let style = TextStyle {
            size: CellSize::Large,
            colour: vec3(1.0, 0.85, 0.6) * strength,
            glow: 0.4,
        };
        overlay.centred_text(middle, "T H E   C H A P E L", style);
    }
}
