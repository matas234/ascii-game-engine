use std::collections::HashSet;
use std::hash::Hash;

use glam::Vec2;
pub use winit::event::MouseButton;
pub use winit::keyboard::KeyCode;

/// Held buttons, plus the presses and releases not yet seen by an update.
#[derive(Clone, Debug)]
struct ButtonState<Button> {
    held: HashSet<Button>,
    pressed: HashSet<Button>,
    released: HashSet<Button>,
}

impl<Button> Default for ButtonState<Button> {
    fn default() -> Self {
        Self {
            held: HashSet::new(),
            pressed: HashSet::new(),
            released: HashSet::new(),
        }
    }
}

impl<Button: Copy + Eq + Hash> ButtonState<Button> {
    fn press(&mut self, button: Button) {
        // Key repeat sends presses for a button that is already down.
        if self.held.insert(button) {
            self.pressed.insert(button);
        }
    }

    fn release(&mut self, button: Button) {
        if self.held.remove(&button) {
            self.released.insert(button);
        }
    }

    fn forget(&mut self, button: Button) {
        self.held.remove(&button);
        self.pressed.remove(&button);
        self.released.remove(&button);
    }

    fn release_all(&mut self) {
        self.released.extend(self.held.drain());
    }

    fn forget_edges(&mut self) {
        self.pressed.clear();
        self.released.clear();
    }
}

/// What the player did, as seen by a fixed update.
///
/// Presses, releases and scrolling are kept until the update that sees them
/// ends, so a tap between two updates is never missed or seen twice.
#[derive(Clone, Debug, Default)]
pub struct Input {
    keys: ButtonState<KeyCode>,
    buttons: ButtonState<MouseButton>,
    cursor: Option<Vec2>,
    scroll: f32,
}

/// The part of the input that panels on the screen keep to themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Taken {
    /// The cursor, its buttons and the wheel.
    pub pointer: bool,
    pub keys: TakenKeys,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TakenKeys {
    None,
    Only(KeyCode),
    All,
}

impl Input {
    /// Input with some keys held down, to play without a window.
    pub fn holding(keys: impl IntoIterator<Item = KeyCode>) -> Self {
        let mut input = Self::default();
        keys.into_iter().for_each(|key| input.record_key(key, true));
        input
    }

    pub fn key_held(&self, key: KeyCode) -> bool {
        self.keys.held.contains(&key)
    }

    pub fn key_pressed(&self, key: KeyCode) -> bool {
        self.keys.pressed.contains(&key)
    }

    pub fn key_released(&self, key: KeyCode) -> bool {
        self.keys.released.contains(&key)
    }

    pub fn button_held(&self, button: MouseButton) -> bool {
        self.buttons.held.contains(&button)
    }

    pub fn button_pressed(&self, button: MouseButton) -> bool {
        self.buttons.pressed.contains(&button)
    }

    pub fn button_released(&self, button: MouseButton) -> bool {
        self.buttons.released.contains(&button)
    }

    /// In pixels from the top left, or `None` while outside the window or over a
    /// panel.
    pub fn cursor(&self) -> Option<Vec2> {
        self.cursor
    }

    /// Scrolled lines since the last update, positive away from the user.
    pub fn scroll(&self) -> f32 {
        self.scroll
    }

    /// A vector from four keys. Its length is at most 1, so going diagonally is
    /// not faster.
    pub fn direction(
        &self,
        negative_x: KeyCode,
        positive_x: KeyCode,
        negative_y: KeyCode,
        positive_y: KeyCode,
    ) -> Vec2 {
        let axis = |negative, positive| {
            f32::from(self.key_held(positive)) - f32::from(self.key_held(negative))
        };
        Vec2::new(axis(negative_x, positive_x), axis(negative_y, positive_y))
            .clamp_length_max(1.0)
    }

    /// The input that is left for the game.
    pub(crate) fn without(&self, taken: &Taken) -> Self {
        let mut left = self.clone();
        match taken.keys {
            TakenKeys::None => {}
            TakenKeys::Only(key) => left.keys.forget(key),
            TakenKeys::All => left.keys = ButtonState::default(),
        }
        if taken.pointer {
            left.buttons = ButtonState::default();
            left.cursor = None;
            left.scroll = 0.0;
        }
        left
    }

    pub(crate) fn record_key(&mut self, key: KeyCode, down: bool) {
        match down {
            true => self.keys.press(key),
            false => self.keys.release(key),
        }
    }

    pub(crate) fn record_button(&mut self, button: MouseButton, down: bool) {
        match down {
            true => self.buttons.press(button),
            false => self.buttons.release(button),
        }
    }

    pub(crate) fn record_cursor(&mut self, cursor: Option<Vec2>) {
        self.cursor = cursor;
    }

    pub(crate) fn record_scroll(&mut self, lines: f32) {
        self.scroll += lines;
    }

    /// A window that lost focus never sees the key-up events.
    pub(crate) fn release_everything(&mut self) {
        self.keys.release_all();
        self.buttons.release_all();
    }

    /// Call after each fixed update, once it has seen the input.
    pub(crate) fn end_update(&mut self) {
        self.keys.forget_edges();
        self.buttons.forget_edges();
        self.scroll = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_is_pressed_and_held_until_released() {
        let mut input = Input::default();
        input.record_key(KeyCode::KeyA, true);
        assert!(input.key_pressed(KeyCode::KeyA));
        assert!(input.key_held(KeyCode::KeyA));
        input.end_update();
        assert!(!input.key_pressed(KeyCode::KeyA));
        assert!(input.key_held(KeyCode::KeyA));
        input.record_key(KeyCode::KeyA, false);
        assert!(input.key_released(KeyCode::KeyA));
        assert!(!input.key_held(KeyCode::KeyA));
        input.end_update();
        assert!(!input.key_released(KeyCode::KeyA));
    }

    #[test]
    fn a_tap_between_updates_is_seen_once() {
        let mut input = Input::default();
        input.record_key(KeyCode::Space, true);
        input.record_key(KeyCode::Space, false);
        assert!(input.key_pressed(KeyCode::Space));
        assert!(input.key_released(KeyCode::Space));
        assert!(!input.key_held(KeyCode::Space));
        input.end_update();
        assert!(!input.key_pressed(KeyCode::Space));
        assert!(!input.key_released(KeyCode::Space));
    }

    #[test]
    fn key_repeat_does_not_press_again() {
        let mut input = Input::default();
        input.record_key(KeyCode::KeyW, true);
        input.end_update();
        input.record_key(KeyCode::KeyW, true);
        assert!(!input.key_pressed(KeyCode::KeyW));
    }

    #[test]
    fn releasing_a_key_that_was_never_down_is_ignored() {
        let mut input = Input::default();
        input.record_key(KeyCode::KeyQ, false);
        assert!(!input.key_released(KeyCode::KeyQ));
    }

    #[test]
    fn mouse_buttons_follow_the_same_rules() {
        let mut input = Input::default();
        input.record_button(MouseButton::Left, true);
        assert!(input.button_pressed(MouseButton::Left));
        assert!(input.button_held(MouseButton::Left));
        assert!(!input.button_held(MouseButton::Right));
        input.end_update();
        input.record_button(MouseButton::Left, false);
        assert!(input.button_released(MouseButton::Left));
        assert!(!input.button_held(MouseButton::Left));
    }

    #[test]
    fn scroll_adds_up_and_is_seen_by_one_update() {
        let mut input = Input::default();
        input.record_scroll(1.0);
        input.record_scroll(2.0);
        assert_eq!(input.scroll(), 3.0);
        input.end_update();
        assert_eq!(input.scroll(), 0.0);
    }

    #[test]
    fn cursor_is_none_until_it_enters_and_after_it_leaves() {
        let mut input = Input::default();
        assert_eq!(input.cursor(), None);
        input.record_cursor(Some(Vec2::new(10.0, 20.0)));
        assert_eq!(input.cursor(), Some(Vec2::new(10.0, 20.0)));
        input.end_update();
        assert_eq!(input.cursor(), Some(Vec2::new(10.0, 20.0)));
        input.record_cursor(None);
        assert_eq!(input.cursor(), None);
    }

    #[test]
    fn losing_focus_releases_everything_for_one_update() {
        let mut input = Input::default();
        input.record_key(KeyCode::KeyA, true);
        input.record_button(MouseButton::Left, true);
        input.end_update();
        input.release_everything();
        assert!(!input.key_held(KeyCode::KeyA));
        assert!(input.key_released(KeyCode::KeyA));
        assert!(!input.button_held(MouseButton::Left));
        assert!(input.button_released(MouseButton::Left));
        input.end_update();
        assert!(!input.key_released(KeyCode::KeyA));
    }

    fn wasd(input: &Input) -> Vec2 {
        input.direction(KeyCode::KeyA, KeyCode::KeyD, KeyCode::KeyS, KeyCode::KeyW)
    }

    #[test]
    fn direction_is_zero_without_keys_and_cancels_opposites() {
        let mut input = Input::default();
        assert_eq!(wasd(&input), Vec2::ZERO);
        input.record_key(KeyCode::KeyA, true);
        input.record_key(KeyCode::KeyD, true);
        assert_eq!(wasd(&input), Vec2::ZERO);
    }

    #[test]
    fn direction_of_one_key_has_length_one() {
        let mut input = Input::default();
        input.record_key(KeyCode::KeyW, true);
        assert_eq!(wasd(&input), Vec2::new(0.0, 1.0));
        input.record_key(KeyCode::KeyW, false);
        input.record_key(KeyCode::KeyA, true);
        assert_eq!(wasd(&input), Vec2::new(-1.0, 0.0));
    }

    #[test]
    fn diagonal_direction_is_not_longer_than_one() {
        let mut input = Input::default();
        input.record_key(KeyCode::KeyW, true);
        input.record_key(KeyCode::KeyD, true);
        let direction = wasd(&input);
        assert!((direction.length() - 1.0).abs() < 1e-6);
        assert!(direction.x > 0.0 && direction.y > 0.0);
    }
}
