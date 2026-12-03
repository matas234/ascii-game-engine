use std::time::{Duration, Instant};

const REPORT_INTERVAL: Duration = Duration::from_secs(1);
// After a stall, such as dragging the window on Windows, the game slows down
// instead of running hundreds of updates to catch up.
const MAX_FRAME_TIME: Duration = Duration::from_millis(250);

/// Measures the time between consecutive frames.
#[derive(Default)]
pub struct FrameClock {
    last_tick: Option<Instant>,
}

impl FrameClock {
    pub fn tick(&mut self) -> Duration {
        let now = Instant::now();
        let delta = self.last_tick.map_or(Duration::ZERO, |last| now - last);
        self.last_tick = Some(now);
        delta
    }
}

/// Turns variable frame times into a whole number of fixed-length updates.
pub struct FixedTimestep {
    step: Duration,
    accumulated: Duration,
}

impl FixedTimestep {
    pub fn new(updates_per_second: u32) -> Self {
        Self {
            step: Duration::from_secs(1) / updates_per_second.max(1),
            accumulated: Duration::ZERO,
        }
    }

    pub fn step(&self) -> Duration {
        self.step
    }

    /// Adds the time since the last frame and returns how many updates are due.
    pub fn advance(&mut self, frame_time: Duration) -> u32 {
        self.accumulated += frame_time.min(MAX_FRAME_TIME);
        let due = (self.accumulated.as_nanos() / self.step.as_nanos()) as u32;
        self.accumulated -= self.step * due;
        due
    }
}

/// Frame rate and average frame time over the last second or so.
pub struct FrameRate {
    pub frames_per_second: u32,
    pub average_frame_time: Duration,
}

/// Counts frames and reports the frame rate once per second.
#[derive(Default)]
pub struct FrameCounter {
    frames: u32,
    elapsed: Duration,
}

impl FrameCounter {
    pub fn record(&mut self, delta: Duration) -> Option<FrameRate> {
        self.frames += 1;
        self.elapsed += delta;
        if self.elapsed < REPORT_INTERVAL {
            return None;
        }
        let per_second = f64::from(self.frames) / self.elapsed.as_secs_f64();
        let rate = FrameRate {
            frames_per_second: per_second.round() as u32,
            average_frame_time: self.elapsed / self.frames,
        };
        *self = Self::default();
        Some(rate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_frames_carry_over_to_the_next_update() {
        let mut timestep = FixedTimestep::new(100);
        assert_eq!(timestep.advance(Duration::from_millis(6)), 0);
        assert_eq!(timestep.advance(Duration::from_millis(6)), 1);
        assert_eq!(timestep.advance(Duration::from_millis(8)), 1);
    }

    #[test]
    fn long_frames_run_several_updates() {
        let mut timestep = FixedTimestep::new(100);
        assert_eq!(timestep.advance(Duration::from_millis(35)), 3);
        assert_eq!(timestep.advance(Duration::from_millis(5)), 1);
    }

    #[test]
    fn a_stall_is_limited_to_the_maximum_frame_time() {
        let mut timestep = FixedTimestep::new(100);
        assert_eq!(timestep.advance(Duration::from_secs(5)), 25);
    }

    #[test]
    fn the_frame_rate_is_reported_once_a_second() {
        let mut counter = FrameCounter::default();
        for _ in 0..39 {
            assert!(counter.record(Duration::from_millis(25)).is_none());
        }
        let rate = counter.record(Duration::from_millis(25)).unwrap();
        assert_eq!(rate.frames_per_second, 40);
        assert_eq!(rate.average_frame_time, Duration::from_millis(25));
        assert!(counter.record(Duration::from_millis(25)).is_none());
    }
}
