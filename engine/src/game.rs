use std::sync::Arc;

use glam::Vec2;
use winit::window::Window;

use crate::app::{AppError, AppSettings, Input, Stage, StageError, Tick, run_window};
use crate::render::{Gpu, Renderer, WindowSurface};
use crate::scene::World;
use crate::ui::{Ui, UiState};

/// A game changes its world a fixed number of times a second. The engine draws it as
/// often as it can and glides between those changes.
pub trait Game: 'static {
    fn update(&mut self, world: &mut World, input: &Input, tick: &Tick);

    /// Adds the panels on the screen: health, menus, names over heads. Runs after
    /// every update, and shows what it adds until the next one.
    fn ui(&mut self, _world: &mut World, _ui: &mut Ui) {}

    fn wants_to_quit(&self) -> bool {
        false
    }
}

/// One update of a game and the panels that go with it. The game does not see input
/// that is meant for a panel.
pub(crate) fn update<G: Game>(
    (game, world, ui): (&mut G, &mut World, &mut UiState),
    input: &Input,
    tick: &Tick,
    screen: [u32; 2],
) {
    let left = input.without(&ui.take_input(input));
    world.begin_tick(tick.seconds);
    game.update(world, &left, tick);
    ui.begin();
    game.ui(world, &mut Ui::new(ui, input));
    ui.finish(screen, &world.camera);
}

/// Opens a window and plays. `start` fills the world and makes the game.
pub fn run<G: Game>(
    settings: AppSettings,
    start: impl FnOnce(&mut World) -> Result<G, StageError> + 'static,
) -> Result<(), AppError> {
    let vsync = settings.vsync;
    run_window(settings, move |window| {
        Ok(Box::new(Playing::new(window, vsync, start)?))
    })
}

/// A game in its window.
struct Playing<G> {
    game: G,
    world: World,
    ui: UiState,
    renderer: Renderer,
    surface: WindowSurface,
}

impl<G: Game> Playing<G> {
    fn new(
        window: Arc<Window>,
        vsync: bool,
        start: impl FnOnce(&mut World) -> Result<G, StageError>,
    ) -> Result<Self, StageError> {
        let (gpu, surface) = Gpu::for_window(window, vsync)?;
        let renderer = Renderer::new(gpu, surface.format(), surface.size())?;
        let mut world = World::default();
        Ok(Self {
            game: start(&mut world)?,
            world,
            ui: UiState::default(),
            renderer,
            surface,
        })
    }
}

impl<G: Game> Stage for Playing<G> {
    fn resize(&mut self, size: [u32; 2]) {
        self.surface.resize(&self.renderer.gpu, size);
        self.renderer.resize(self.surface.size());
    }

    fn update(&mut self, tick: &Tick, input: &Input) {
        let playing = (&mut self.game, &mut self.world, &mut self.ui);
        update(playing, input, tick, self.renderer.size());
    }

    fn render(&mut self, between: f32, cursor: Option<Vec2>) -> Result<(), StageError> {
        let view = self.renderer.screen_view(&self.world, between);
        self.ui.follow(cursor, &view, between);
        let Some(frame) = self.surface.acquire(&self.renderer.gpu) else {
            return Ok(());
        };
        let view = frame.texture.create_view(&Default::default());
        self.renderer
            .render(&mut self.world, &self.ui, between, &view)?;
        self.renderer.gpu.queue.present(frame);
        Ok(())
    }

    fn wants_to_quit(&self) -> bool {
        self.game.wants_to_quit()
    }
}
