use std::f32::consts::FRAC_PI_4;

use bevy::prelude::Resource;
use glam::Vec2;

/// Wind along the ground. Change it whenever you like: gusts that are under way carry
/// on from where they are. Shaders feel it through `wind_at`.
#[derive(Clone, Copy, Debug, PartialEq, Resource)]
pub struct Wind {
    /// Where it blows to, in radians anticlockwise from the x axis.
    pub direction: f32,
    /// Metres a second, on average.
    pub strength: f32,
    /// How much gusts stand out, from 0 for an even wind to 1 for one that dies down
    /// between them.
    pub gusts: f32,
    /// How restless it is, 0 to 1. Gusts then veer off and change on their way.
    pub volatility: f32,
    /// Metres from one gust to the next.
    pub gust_size: f32,
}

impl Default for Wind {
    /// No wind.
    fn default() -> Self {
        Self {
            direction: FRAC_PI_4,
            strength: 0.0,
            gusts: 0.7,
            volatility: 0.3,
            gust_size: 5.0,
        }
    }
}

impl Wind {
    const SMALLEST_GUST: f32 = 0.5;

    pub(crate) fn towards(&self) -> Vec2 {
        Vec2::from_angle(self.direction)
    }

    pub(crate) fn gusts_per_metre(&self) -> f32 {
        self.gust_size.max(Self::SMALLEST_GUST).recip()
    }
}

/// How far the pattern of gusts has come. It is added up over time, because working it
/// out from the time alone would make all gusts jump when the wind changes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct GustDrift {
    /// Gusts that have passed over a point.
    pub travelled: f32,
    /// How many times the pattern has turned into another one.
    pub changed: f32,
}

impl GustDrift {
    pub fn after(self, wind: &Wind, seconds: f32) -> Self {
        const CALM_CHANGES_PER_SECOND: f32 = 0.05;
        const WILD_CHANGES_PER_SECOND: f32 = 1.0;
        let gusts_per_second = wind.strength * wind.gusts_per_metre();
        let changes_per_second =
            CALM_CHANGES_PER_SECOND + WILD_CHANGES_PER_SECOND * wind.volatility;
        Self {
            travelled: self.travelled + gusts_per_second * seconds,
            changed: self.changed + changes_per_second * seconds,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gusts_carry_on_from_where_they_are_when_the_wind_changes() {
        let breeze = Wind {
            strength: 2.0,
            gust_size: 4.0,
            ..Wind::default()
        };
        let gale = Wind {
            strength: 8.0,
            ..breeze
        };
        let long_breeze = GustDrift::default().after(&breeze, 100.0);
        let moment = long_breeze.after(&gale, 0.01);
        assert!((long_breeze.travelled - 50.0).abs() < 1e-3);
        assert!((moment.travelled - long_breeze.travelled - 0.02).abs() < 1e-3);
    }

    #[test]
    fn a_gust_without_size_does_not_break_the_wind() {
        let wind = Wind {
            strength: 1.0,
            gust_size: 0.0,
            ..Wind::default()
        };
        assert!(GustDrift::default().after(&wind, 1.0).travelled.is_finite());
    }
}
