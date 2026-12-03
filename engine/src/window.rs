use std::sync::Arc;
use std::time::Duration;

use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use crate::renderer::Renderer;
use crate::scene::Scene;
use crate::timing::{FixedTimestep, FrameClock, FrameCounter, FrameRate};
use crate::{Game, Input, Settings};

const WINDOW_WIDTH: u32 = 1280;
const WINDOW_HEIGHT: u32 = 720;

struct App {
    settings: Settings,
    game: Box<dyn Game>,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    scene: Option<Scene>,
    clock: FrameClock,
    timestep: FixedTimestep,
    input: Input,
    frame_counter: FrameCounter,
}

impl App {
    fn new(settings: Settings, game: Box<dyn Game>) -> Self {
        let timestep = FixedTimestep::new(settings.updates_per_second);
        Self {
            settings,
            game,
            window: None,
            renderer: None,
            scene: None,
            clock: FrameClock::default(),
            timestep,
            input: Input::default(),
            frame_counter: FrameCounter::default(),
        }
    }

    fn create_window(&mut self, event_loop: &ActiveEventLoop) {
        let attributes = Window::default_attributes()
            .with_title(self.settings.title.as_str())
            .with_inner_size(winit::dpi::LogicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT));
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .expect("failed to create window"),
        );
        let renderer =
            pollster::block_on(Renderer::new(window.clone(), self.settings.vsync));
        let size = window.inner_size();
        let screen_size = [size.width, size.height];
        self.scene = Some(Scene::new(renderer.character_width(), screen_size));
        self.renderer = Some(renderer);
        self.window = Some(window);
    }

    fn redraw(&mut self) {
        let delta = self.clock.tick();
        self.run_updates(delta);
        let (Some(renderer), Some(scene)) =
            (self.renderer.as_mut(), self.scene.as_mut())
        else {
            return;
        };
        scene.clear();
        self.game.draw(scene);
        renderer.render(scene);
        // Windows skips about_to_wait while the user drags the window's edge,
        // so the next frame is asked for here too.
        if let Some(window) = self.window.as_ref() {
            window.request_redraw();
        }
        if let Some(rate) = self.frame_counter.record(delta) {
            self.show_frame_rate(&rate);
        }
    }

    fn show_frame_rate(&self, rate: &FrameRate) {
        let fps = rate.frames_per_second;
        if let Some(window) = self.window.as_ref() {
            window.set_title(&format!("{} - {fps} fps", self.settings.title));
        }
        if self.settings.report_frame_time {
            let milliseconds = rate.average_frame_time.as_secs_f64() * 1000.0;
            println!("frame time {milliseconds:.2} ms ({fps} fps)");
        }
    }

    fn run_updates(&mut self, frame_time: Duration) {
        self.locate_cursor();
        for _ in 0..self.timestep.advance(frame_time) {
            self.game.update(self.timestep.step(), &self.input);
            self.input.end_update();
        }
    }

    fn locate_cursor(&mut self) {
        let (Some(window), Some(scene)) = (self.window.as_ref(), self.scene.as_ref())
        else {
            return;
        };
        let size = window.inner_size();
        self.input
            .locate_cursor(&scene.camera, [size.width, size.height]);
    }

    fn resize_renderer(&mut self, width: u32, height: u32) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.resize(width, height);
        }
        if let Some(scene) = self.scene.as_mut() {
            scene.resize([width, height]);
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            self.create_window(event_loop);
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        self.input.handle_event(&event);
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => self.resize_renderer(size.width, size.height),
            WindowEvent::RedrawRequested => self.redraw(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = self.window.as_ref() {
            window.request_redraw();
        }
    }
}

pub fn run_window(settings: Settings, game: Box<dyn Game>) {
    let event_loop = EventLoop::new().expect("failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::new(settings, game);
    event_loop.run_app(&mut app).expect("event loop failed");
}
