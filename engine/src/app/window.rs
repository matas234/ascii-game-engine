use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::Vec2;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::error::{EventLoopError, OsError};
use winit::event::{ElementState, KeyEvent, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use super::clock::{FixedClock, Tick};
use super::frame_stats::FrameStats;
use super::input::Input;
use super::settings::AppSettings;

const TITLE_REFRESH: Duration = Duration::from_millis(500);
const PIXELS_PER_SCROLL_LINE: f32 = 40.0;

pub type StageError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("the event loop failed")]
    EventLoop(#[from] EventLoopError),
    #[error("could not create the window")]
    Window(#[from] OsError),
    #[error("the stage failed")]
    Stage(#[source] StageError),
}

/// What the window loop drives: the game and its renderer.
pub(crate) trait Stage {
    fn resize(&mut self, size: [u32; 2]);
    fn update(&mut self, tick: &Tick, input: &Input);
    /// `between` is how far the frame is between the last two ticks, 0 to 1. The
    /// cursor may have moved since the last tick.
    fn render(&mut self, between: f32, cursor: Option<Vec2>) -> Result<(), StageError>;
    fn wants_to_quit(&self) -> bool;
}

type MakeStage = Box<dyn FnOnce(Arc<Window>) -> Result<Box<dyn Stage>, StageError>>;

#[derive(PartialEq)]
enum Flow {
    Continue,
    Quit,
}

pub(crate) fn run_window(
    settings: AppSettings,
    make_stage: impl FnOnce(Arc<Window>) -> Result<Box<dyn Stage>, StageError> + 'static,
) -> Result<(), AppError> {
    let event_loop = build_event_loop()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = WindowApp {
        settings,
        make_stage: Some(Box::new(make_stage)),
        running: None,
        failure: None,
    };
    event_loop.run_app(&mut app)?;
    app.failure.map_or(Ok(()), Err)
}

fn build_event_loop() -> Result<EventLoop<()>, EventLoopError> {
    let mut builder = EventLoop::builder();
    // Lets tests, which never run on the main thread, open a window.
    #[cfg(windows)]
    winit::platform::windows::EventLoopBuilderExtWindows::with_any_thread(
        &mut builder,
        true,
    );
    builder.build()
}

struct WindowApp {
    settings: AppSettings,
    make_stage: Option<MakeStage>,
    running: Option<Running>,
    failure: Option<AppError>,
}

impl WindowApp {
    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<(), AppError> {
        let Some(make_stage) = self.make_stage.take() else {
            return Ok(());
        };
        let window =
            Arc::new(event_loop.create_window(window_attributes(&self.settings))?);
        let stage = make_stage(window.clone()).map_err(AppError::Stage)?;
        self.running = Some(Running::new(&self.settings, window, stage));
        Ok(())
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: AppError) {
        self.failure = Some(error);
        event_loop.exit();
    }
}

impl ApplicationHandler for WindowApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Err(error) = self.start(event_loop) {
            self.fail(event_loop, error);
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(running) = self.running.as_mut() else {
            return;
        };
        match running.handle_event(event) {
            Ok(Flow::Continue) => {}
            Ok(Flow::Quit) => event_loop.exit(),
            Err(error) => self.fail(event_loop, error),
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(running) = self.running.as_ref() else {
            return;
        };
        if running.minimised {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        event_loop.set_control_flow(ControlFlow::Poll);
        running.window.request_redraw();
    }
}

fn window_attributes(settings: &AppSettings) -> winit::window::WindowAttributes {
    let [width, height] = settings.size;
    let fullscreen = settings.fullscreen.then_some(Fullscreen::Borderless(None));
    Window::default_attributes()
        .with_title(settings.title.as_str())
        .with_inner_size(PhysicalSize::new(width, height))
        .with_fullscreen(fullscreen)
}

struct Running {
    title: String,
    window: Arc<Window>,
    stage: Box<dyn Stage>,
    input: Input,
    clock: FixedClock,
    stats: FrameStats,
    last_frame: Instant,
    since_title_refresh: Duration,
    minimised: bool,
}

impl Running {
    fn new(settings: &AppSettings, window: Arc<Window>, stage: Box<dyn Stage>) -> Self {
        Self {
            title: settings.title.clone(),
            window,
            stage,
            input: Input::default(),
            clock: FixedClock::new(settings.updates_per_second),
            stats: FrameStats::default(),
            last_frame: Instant::now(),
            since_title_refresh: Duration::ZERO,
            minimised: false,
        }
    }

    fn handle_event(&mut self, event: WindowEvent) -> Result<Flow, AppError> {
        match event {
            WindowEvent::CloseRequested => return Ok(Flow::Quit),
            WindowEvent::RedrawRequested => return self.redraw(),
            WindowEvent::Resized(size) => self.resize(size),
            WindowEvent::Focused(false) => self.input.release_everything(),
            WindowEvent::KeyboardInput { event, .. } => self.handle_key(&event),
            WindowEvent::CursorMoved { position, .. } => {
                let cursor = Vec2::new(position.x as f32, position.y as f32);
                self.input.record_cursor(Some(cursor));
            }
            WindowEvent::CursorLeft { .. } => self.input.record_cursor(None),
            WindowEvent::MouseInput { state, button, .. } => {
                self.input.record_button(button, state.is_pressed());
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.input.record_scroll(scroll_lines(delta));
            }
            _ => {}
        }
        Ok(Flow::Continue)
    }

    fn resize(&mut self, size: PhysicalSize<u32>) {
        self.minimised = size.width == 0 || size.height == 0;
        if self.minimised {
            return;
        }
        // The time spent minimised is not a frame.
        self.last_frame = Instant::now();
        self.stage.resize([size.width, size.height]);
    }

    fn handle_key(&mut self, event: &KeyEvent) {
        let PhysicalKey::Code(key) = event.physical_key else {
            return;
        };
        self.input.record_key(key, event.state.is_pressed());
        let toggles = key == KeyCode::F11 && event.state == ElementState::Pressed;
        if toggles && !event.repeat {
            self.toggle_fullscreen();
        }
    }

    fn toggle_fullscreen(&self) {
        let fullscreen = match self.window.fullscreen() {
            Some(_) => None,
            None => Some(Fullscreen::Borderless(None)),
        };
        self.window.set_fullscreen(fullscreen);
    }

    fn redraw(&mut self) -> Result<Flow, AppError> {
        if self.minimised {
            return Ok(Flow::Continue);
        }
        let elapsed = self.lap();
        let between = self.run_updates(elapsed);
        let cursor = self.input.cursor();
        self.stage
            .render(between, cursor)
            .map_err(AppError::Stage)?;
        self.refresh_title(elapsed);
        // Windows runs its own loop while the window is dragged or resized and
        // skips about_to_wait, so the next frame is requested here as well.
        self.window.request_redraw();
        match self.stage.wants_to_quit() {
            true => Ok(Flow::Quit),
            false => Ok(Flow::Continue),
        }
    }

    fn lap(&mut self) -> Duration {
        let now = Instant::now();
        let elapsed = now - self.last_frame;
        self.last_frame = now;
        elapsed
    }

    fn run_updates(&mut self, elapsed: Duration) -> f32 {
        let advance = self.clock.advance(elapsed);
        for number in advance.ticks {
            self.stage.update(&self.clock.tick(number), &self.input);
            self.input.end_update();
        }
        advance.between
    }

    fn refresh_title(&mut self, elapsed: Duration) {
        self.stats.record(elapsed);
        self.since_title_refresh += elapsed;
        if self.since_title_refresh < TITLE_REFRESH {
            return;
        }
        self.since_title_refresh = Duration::ZERO;
        let Some(summary) = self.stats.summary() else {
            return;
        };
        let title = format!(
            "{} - {:.0} fps  {:.2} ms (99th {:.2} ms)",
            self.title,
            summary.frames_per_second(),
            summary.average.as_secs_f64() * 1000.0,
            summary.percentile_99.as_secs_f64() * 1000.0,
        );
        self.window.set_title(&title);
    }
}

fn scroll_lines(delta: MouseScrollDelta) -> f32 {
    match delta {
        MouseScrollDelta::LineDelta(_, lines) => lines,
        MouseScrollDelta::PixelDelta(pixels) => {
            pixels.y as f32 / PIXELS_PER_SCROLL_LINE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    struct QuitAfter {
        frames: u32,
        rendered: Rc<Cell<u32>>,
        fail_on_render: bool,
    }

    impl Stage for QuitAfter {
        fn resize(&mut self, _size: [u32; 2]) {}

        fn update(&mut self, _tick: &Tick, _input: &Input) {}

        fn render(
            &mut self,
            _between: f32,
            _cursor: Option<Vec2>,
        ) -> Result<(), StageError> {
            self.rendered.set(self.rendered.get() + 1);
            match self.fail_on_render {
                true => Err("render failed".into()),
                false => Ok(()),
            }
        }

        fn wants_to_quit(&self) -> bool {
            self.rendered.get() >= self.frames
        }
    }

    fn run_quit_after(
        frames: u32,
        fail_on_render: bool,
    ) -> (Result<(), AppError>, u32) {
        let rendered = Rc::new(Cell::new(0));
        let shared = rendered.clone();
        let result = run_window(AppSettings::titled("window test"), move |_window| {
            Ok(Box::new(QuitAfter {
                frames,
                rendered: shared,
                fail_on_render,
            }) as Box<dyn Stage>)
        });
        (result, rendered.get())
    }

    // These open a real window, and winit allows one event loop per process, so run
    // them one at a time: cargo test -- --ignored <test name>.
    #[test]
    #[ignore = "opens a window"]
    fn closes_itself_after_thirty_frames() {
        let (result, rendered) = run_quit_after(30, false);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(rendered, 30);
    }

    #[test]
    #[ignore = "opens a window"]
    fn a_stage_error_comes_back_as_an_app_error() {
        let (result, rendered) = run_quit_after(30, true);
        assert!(matches!(result, Err(AppError::Stage(_))));
        assert_eq!(rendered, 1);
    }

    #[test]
    fn scroll_lines_converts_pixels_to_lines() {
        let delta =
            MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(0.0, 80.0));
        assert_eq!(scroll_lines(delta), 2.0);
        assert_eq!(scroll_lines(MouseScrollDelta::LineDelta(0.0, -1.0)), -1.0);
    }
}
