use std::collections::VecDeque;
use std::time::Duration;

const WINDOW: Duration = Duration::from_millis(500);

/// Frame time figures over the last half second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameSummary {
    pub average: Duration,
    pub percentile_99: Duration,
}

impl FrameSummary {
    pub fn frames_per_second(&self) -> f32 {
        1.0 / self.average.as_secs_f32()
    }
}

#[derive(Debug, Default)]
pub struct FrameStats {
    frames: VecDeque<Duration>,
    total: Duration,
}

impl FrameStats {
    pub fn record(&mut self, frame_time: Duration) {
        self.frames.push_back(frame_time);
        self.total += frame_time;
        while self.total > WINDOW && self.frames.len() > 1 {
            self.total -= self.frames.pop_front().unwrap_or_default();
        }
    }

    /// `None` until a frame with a length has been recorded.
    pub fn summary(&self) -> Option<FrameSummary> {
        let count = u32::try_from(self.frames.len()).ok()?;
        if self.total.is_zero() {
            return None;
        }
        Some(FrameSummary {
            average: self.total / count,
            percentile_99: self.percentile_99(),
        })
    }

    // Nearest rank: the smallest frame time that 99% of the frames stay within.
    fn percentile_99(&self) -> Duration {
        let mut sorted: Vec<Duration> = self.frames.iter().copied().collect();
        sorted.sort_unstable();
        let rank = (sorted.len() * 99).div_ceil(100);
        sorted[rank.saturating_sub(1)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn millis(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn has_no_summary_before_any_frame() {
        assert_eq!(FrameStats::default().summary(), None);
    }

    #[test]
    fn averages_equal_frames() {
        let mut stats = FrameStats::default();
        (0..10).for_each(|_| stats.record(millis(10)));
        let summary = stats.summary().expect("frames were recorded");
        assert_eq!(summary.average, millis(10));
        assert_eq!(summary.percentile_99, millis(10));
        assert!((summary.frames_per_second() - 100.0).abs() < 1e-3);
    }

    #[test]
    fn drops_frames_older_than_half_a_second() {
        let mut stats = FrameStats::default();
        (0..50).for_each(|_| stats.record(millis(10)));
        (0..120).for_each(|_| stats.record(millis(5)));
        let summary = stats.summary().expect("frames were recorded");
        assert_eq!(summary.average, millis(5));
    }

    #[test]
    fn one_slow_frame_in_a_hundred_stays_out_of_the_percentile() {
        let mut stats = FrameStats::default();
        (0..99).for_each(|_| stats.record(Duration::from_micros(2000)));
        stats.record(millis(40));
        let summary = stats.summary().expect("frames were recorded");
        assert_eq!(summary.percentile_99, Duration::from_micros(2000));
    }

    #[test]
    fn two_slow_frames_in_a_hundred_show_in_the_percentile() {
        let mut stats = FrameStats::default();
        (0..98).for_each(|_| stats.record(Duration::from_micros(2000)));
        (0..2).for_each(|_| stats.record(millis(30)));
        let summary = stats.summary().expect("frames were recorded");
        assert_eq!(summary.percentile_99, millis(30));
    }

    #[test]
    fn keeps_a_single_frame_longer_than_the_window() {
        let mut stats = FrameStats::default();
        stats.record(Duration::from_secs(2));
        let summary = stats.summary().expect("frames were recorded");
        assert_eq!(summary.average, Duration::from_secs(2));
    }
}
