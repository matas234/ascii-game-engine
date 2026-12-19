use std::ops::Range;
use std::time::Duration;

// After a stall, such as dragging the window on Windows, the game slows down
// instead of running hundreds of updates to catch up.
const LONGEST_FRAME: Duration = Duration::from_millis(250);

/// One fixed update.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    /// Length of every tick.
    pub seconds: f32,
    /// Game time at the start of this tick.
    pub time: f32,
    /// Starts at 0 and counts every tick that runs.
    pub number: u64,
}

/// What one frame has to do.
#[derive(Clone, Debug, PartialEq)]
pub struct Advance {
    /// Numbers of the ticks to run now, to pass to `FixedClock::tick`.
    pub ticks: Range<u64>,
    /// How far the frame is between the last two ticks, 0 up to 1.
    pub between: f32,
}

/// Turns the variable time of each frame into whole fixed ticks.
#[derive(Debug)]
pub struct FixedClock {
    step: Duration,
    leftover: Duration,
    next_number: u64,
}

impl FixedClock {
    pub fn new(updates_per_second: std::num::NonZeroU32) -> Self {
        let step = Duration::from_secs(1) / updates_per_second.get();
        Self {
            step: step.max(Duration::from_nanos(1)),
            leftover: Duration::ZERO,
            next_number: 0,
        }
    }

    pub fn advance(&mut self, elapsed: Duration) -> Advance {
        self.leftover += elapsed.min(LONGEST_FRAME);
        let due = self.leftover.as_nanos() / self.step.as_nanos();
        let due = u32::try_from(due).unwrap_or(u32::MAX);
        self.leftover -= self.step * due;
        let first = self.next_number;
        self.next_number += u64::from(due);
        Advance {
            ticks: first..self.next_number,
            between: self.leftover.as_secs_f32() / self.step.as_secs_f32(),
        }
    }

    pub fn tick(&self, number: u64) -> Tick {
        let seconds = self.step.as_secs_f64();
        Tick {
            seconds: seconds as f32,
            time: (number as f64 * seconds) as f32,
            number,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::NonZeroU32;

    fn clock(updates_per_second: u32) -> FixedClock {
        FixedClock::new(NonZeroU32::new(updates_per_second).expect("non-zero"))
    }

    fn millis(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn a_short_frame_runs_no_tick_and_reports_progress() {
        let mut clock = clock(100);
        let advance = clock.advance(millis(4));
        assert!(advance.ticks.is_empty());
        assert!((advance.between - 0.4).abs() < 1e-5);
    }

    #[test]
    fn leftover_time_carries_into_the_next_frame() {
        let mut clock = clock(100);
        clock.advance(millis(6));
        let advance = clock.advance(millis(6));
        assert_eq!(advance.ticks, 0..1);
        assert!((advance.between - 0.2).abs() < 1e-5);
    }

    #[test]
    fn a_long_frame_runs_several_ticks_with_consecutive_numbers() {
        let mut clock = clock(100);
        assert_eq!(clock.advance(millis(35)).ticks, 0..3);
        assert_eq!(clock.advance(millis(20)).ticks, 3..5);
    }

    #[test]
    fn between_stays_below_one() {
        let mut clock = clock(60);
        for frame in 1..200 {
            let advance = clock.advance(Duration::from_micros(1000 + frame * 37));
            assert!((0.0..1.0).contains(&advance.between));
        }
    }

    #[test]
    fn a_stall_is_capped_instead_of_caught_up() {
        let mut clock = clock(100);
        assert_eq!(clock.advance(Duration::from_secs(10)).ticks, 0..25);
        assert!(clock.advance(Duration::ZERO).ticks.is_empty());
    }

    #[test]
    fn time_advances_with_the_tick_number() {
        let tick = clock(50).tick(100);
        assert_eq!(tick.number, 100);
        assert!((tick.seconds - 0.02).abs() < 1e-7);
        assert!((tick.time - 2.0).abs() < 1e-4);
    }

    #[test]
    fn extreme_rates_do_not_divide_by_zero() {
        let mut clock = clock(u32::MAX);
        let advance = clock.advance(millis(1));
        assert!(advance.ticks.end > 0);
    }
}
