//! The window, the input and the fixed-step clock.

mod clock;
mod frame_stats;
mod input;
mod settings;
mod window;

pub use clock::{Advance, FixedClock, Tick};
pub use frame_stats::{FrameStats, FrameSummary};
pub use input::{Input, KeyCode, MouseButton};
pub(crate) use input::{Taken, TakenKeys};
pub use settings::AppSettings;
pub use window::{AppError, StageError};
pub(crate) use window::{Stage, run_window};
