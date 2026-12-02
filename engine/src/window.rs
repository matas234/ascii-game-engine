use std::sync::Arc;

use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use crate::renderer::Renderer;
use crate::scene::Scene;
use crate::timing::{FrameClock, FrameTimeReport};
use crate::{Game, Settings};

const WINDOW_WIDTH: u32 = 1280;
const WINDOW_HEIGHT: u32 = 720;

struct App {
    settings: Settings,
    game: Box<dyn Game>,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    scene: Option<Scene>,
    clock: FrameClock,
    report: Option<FrameTimeReport>,
}

impl App {
    fn new(settings: Settings, game: Box<dyn Game>) -> Self {
        let report = settings.report_frame_time.then(FrameTimeReport::new);
        Self {
            settings,
            game,
            window: None,
            renderer: None,
            scene: None,
            clock: FrameClock::default(),
            report,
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
        self.scene = Some(Scene::new(renderer.character_width()));
        self.renderer = Some(renderer);
        self.window = Some(window);
    }

    fn redraw(&mut self) {
        let delta = self.clock.tick();
        self.game.update(delta);
        let (Some(renderer), Some(scene)) =
            (self.renderer.as_mut(), self.scene.as_mut())
        else {
            return;
        };
        scene.clear();
        self.game.draw(scene);
        renderer.render(scene);
        if let Some(report) = self.report.as_mut() {
            report.record(delta);
        }
    }

    fn resize_renderer(&mut self, width: u32, height: u32) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.resize(width, height);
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
