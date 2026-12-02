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

/// Prints the average frame time once per second.
pub struct FrameTimeReport {
    frames: u32,
    elapsed: Duration,
}

impl FrameTimeReport {
    pub fn new() -> Self {
        Self {
            frames: 0,
            elapsed: Duration::ZERO,
        }
    }

    pub fn record(&mut self, delta: Duration) {
        self.frames += 1;
        self.elapsed += delta;
        if self.elapsed < REPORT_INTERVAL {
            return;
        }
        let average = self.elapsed / self.frames;
        let milliseconds = average.as_secs_f64() * 1000.0;
        println!("frame time {milliseconds:.2} ms ({} fps)", self.frames);
        *self = Self::new();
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
}
