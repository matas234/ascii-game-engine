//! Splits the input between the panels and the game.

use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::Key;
use bevy::input::mouse::{
    AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit,
};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use super::state::UiState;

const PIXELS_PER_LINE: f32 = 40.0;

/// All input of this frame, also what panels keep from the game. Use it for keys that
/// open and close panels. Everything else reads Bevy's own input, where what panels took
/// is missing.
#[derive(Clone, Debug, Default, Resource)]
pub struct PlayerInput {
    pub keys: ButtonInput<KeyCode>,
    pub letters: ButtonInput<Key>,
    pub buttons: ButtonInput<MouseButton>,
    /// In pixels from the window's top left corner.
    pub cursor: Option<Vec2>,
    /// Scrolled lines, positive away from the player.
    pub scroll: f32,
}

/// The cursor, in pixels from the window's top left corner. `None` outside the window
/// and over a panel. Bevy's `Window` has it over panels too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Resource)]
pub struct GameCursor(pub Option<Vec2>);

/// The part of the input that panels keep to themselves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Resource)]
pub(crate) struct Taken {
    /// The cursor, its buttons and the wheel.
    pub pointer: bool,
    pub keys: TakenKeys,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TakenKeys {
    #[default]
    None,
    Escape,
    All,
}

/// What games read.
#[derive(SystemParam)]
pub(crate) struct GameInput<'w> {
    keys: ResMut<'w, ButtonInput<KeyCode>>,
    letters: ResMut<'w, ButtonInput<Key>>,
    buttons: ResMut<'w, ButtonInput<MouseButton>>,
    scroll: ResMut<'w, AccumulatedMouseScroll>,
    motion: ResMut<'w, AccumulatedMouseMotion>,
}

/// Bevy only hears of presses and releases. Without this it would forget what is held
/// while a panel has it, and take a key that repeats for a new press.
pub(crate) fn give_back(
    mut game: GameInput,
    player: Res<PlayerInput>,
    taken: Res<Taken>,
) {
    if taken.pointer {
        game.buttons.clone_from(&player.buttons);
    }
    if taken.keys != TakenKeys::None {
        game.keys.clone_from(&player.keys);
        game.letters.clone_from(&player.letters);
    }
}

pub(crate) fn take_input(
    mut game: GameInput,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut player: ResMut<PlayerInput>,
    mut cursor: ResMut<GameCursor>,
    mut taken: ResMut<Taken>,
    mut state: ResMut<UiState>,
) {
    let window = windows.single().ok();
    *player = game.read(window.and_then(Window::physical_cursor_position));
    *taken = state.take_input(&player);
    game.lose(&taken);
    cursor.0 = player.cursor.filter(|_| !taken.pointer);
    state.begin();
}

impl GameInput<'_> {
    fn read(&self, cursor: Option<Vec2>) -> PlayerInput {
        let scrolled = self.scroll.delta.y;
        PlayerInput {
            keys: self.keys.clone(),
            letters: self.letters.clone(),
            buttons: self.buttons.clone(),
            cursor,
            scroll: match self.scroll.unit {
                MouseScrollUnit::Line => scrolled,
                MouseScrollUnit::Pixel => scrolled / PIXELS_PER_LINE,
            },
        }
    }

    fn lose(&mut self, taken: &Taken) {
        match taken.keys {
            TakenKeys::None => {}
            TakenKeys::Escape => {
                self.keys.reset(KeyCode::Escape);
                self.letters.reset(Key::Escape);
            }
            TakenKeys::All => {
                self.keys.reset_all();
                self.letters.reset_all();
            }
        }
        if taken.pointer {
            self.buttons.reset_all();
            self.scroll.delta = Vec2::ZERO;
            self.motion.delta = Vec2::ZERO;
        }
    }
}
