use engine::prelude::*;

use crate::fields::Ripples;

pub const LEVEL: f32 = -0.1;
const SWELL: f32 = 0.03;

/// Water that things float in and that ripples where they move.
pub struct Pond {
    ripples: FieldId,
}

/// Knows when something that moves through water should make its next ripple.
pub struct Wake {
    stride: f32,
    since_ripple: f32,
}

impl Pond {
    pub fn area() -> Area {
        Area::around(vec2(-4.0, 1.0), Vec2::splat(13.0))
    }

    pub fn waves() -> Ripples {
        Ripples {
            stiffness: 0.4,
            damping: 0.994,
            level: 0.004,
        }
    }

    pub fn fill(world: &mut World, ripples: FieldId) -> Self {
        world.add_water(Water {
            area: Self::area(),
            level: LEVEL,
            swell: SWELL,
        });
        Self { ripples }
    }

    /// Pushes the surface down by up to `depth` metres.
    pub fn press(&self, world: &mut World, position: Vec3, radius: f32, depth: f32) {
        let stamp = Stamp {
            position: position.truncate(),
            radius,
            value: vec4(-depth, 0.0, 0.0, 0.0),
        };
        world.fields.stamp(self.ripples, stamp);
    }
}

impl Wake {
    /// A wake with a ripple after each `stride` metres.
    pub fn every(stride: f32) -> Self {
        Self {
            stride,
            since_ripple: 0.0,
        }
    }

    /// Counts the metres of one update and tells whether a ripple is due.
    pub fn moves(&mut self, metres: f32) -> bool {
        self.since_ripple += metres;
        let is_due = self.since_ripple >= self.stride;
        if is_due {
            self.since_ripple = 0.0;
        }
        is_due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wake_ripples_once_for_each_stride() {
        let mut wake = Wake::every(1.0);
        let ripples = (0..12).filter(|_| wake.moves(0.25)).count();
        assert_eq!(ripples, 3);
    }
}
