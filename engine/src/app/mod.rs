//! The window, the input and the fixed-step clock.

mod clock;
mod frame_stats;
mod input;
mod settings;
// Nothing calls the window loop until the renderer is wired in.
#[allow(dead_code)]
mod window;

pub use clock::{Advance, FixedClock, Tick};
pub use frame_stats::{FrameStats, FrameSummary};
pub use input::{Input, KeyCode, MouseButton};
pub use settings::AppSettings;
pub use window::{AppError, StageError};
#[allow(unused_imports)]
pub(crate) use window::{Stage, run_window};
