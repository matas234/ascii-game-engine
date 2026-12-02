use std::time::{Duration, Instant};

const REPORT_INTERVAL: Duration = Duration::from_secs(1);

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
