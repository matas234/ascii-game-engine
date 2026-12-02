use std::collections::HashSet;
use std::hash::Hash;

use glam::Vec2;
pub use winit::event::MouseButton;
use winit::event::{KeyEvent, WindowEvent};
pub use winit::keyboard::KeyCode;
use winit::keyboard::PhysicalKey;

use crate::camera::Camera;

/// Keyboard and mouse state, as seen by one fixed update.
///
/// "Pressed" and "released" are true for exactly one update, even when a frame runs
/// no updates or several. Keys are physical positions, so WASD stays in place on
/// any keyboard layout.
#[derive(Default)]
pub struct Input {
    keys: Buttons<KeyCode>,
    mouse_buttons: Buttons<MouseButton>,
    cursor_pixels: Option<Vec2>,
    cursor_world: Option<Vec2>,
}

impl Input {
    pub fn key_held(&self, key: KeyCode) -> bool {
        self.keys.held.contains(&key)
    }

    pub fn key_pressed(&self, key: KeyCode) -> bool {
        self.keys.pressed.contains(&key)
    }

    pub fn key_released(&self, key: KeyCode) -> bool {
        self.keys.released.contains(&key)
    }

    pub fn mouse_held(&self, button: MouseButton) -> bool {
        self.mouse_buttons.held.contains(&button)
    }

    pub fn mouse_pressed(&self, button: MouseButton) -> bool {
        self.mouse_buttons.pressed.contains(&button)
    }

    pub fn mouse_released(&self, button: MouseButton) -> bool {
        self.mouse_buttons.released.contains(&button)
    }

    /// The cursor in world units, seen through the camera of the last frame drawn.
    /// `None` while the cursor is outside the window.
    pub fn cursor_position(&self) -> Option<Vec2> {
        self.cursor_world
    }

    pub(crate) fn handle_event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::KeyboardInput { event, .. } => self.handle_key(event),
            WindowEvent::MouseInput { state, button, .. } => {
                self.mouse_buttons.set(*button, state.is_pressed());
            }
            WindowEvent::CursorMoved { position, .. } => {
                let pixels = Vec2::new(position.x as f32, position.y as f32);
                self.cursor_pixels = Some(pixels);
            }
            WindowEvent::CursorLeft { .. } => self.cursor_pixels = None,
            WindowEvent::Focused(false) => self.release_all(),
            _ => {}
        }
    }

    pub(crate) fn locate_cursor(&mut self, camera: &Camera, viewport: [u32; 2]) {
        self.cursor_world = self
            .cursor_pixels
            .map(|pixels| camera.screen_to_world(pixels, viewport));
    }

    /// Call after each update, so presses and releases are seen only once.
    pub(crate) fn end_update(&mut self) {
        self.keys.end_update();
        self.mouse_buttons.end_update();
    }

    fn handle_key(&mut self, event: &KeyEvent) {
        if let PhysicalKey::Code(key) = event.physical_key {
            self.keys.set(key, event.state.is_pressed());
        }
    }

    // Without this, a key held while the window loses focus stays held forever,
    // because the window never sees it released.
    fn release_all(&mut self) {
        self.keys.release_all();
        self.mouse_buttons.release_all();
    }
}

struct Buttons<T> {
    held: HashSet<T>,
    pressed: HashSet<T>,
    released: HashSet<T>,
}

impl<T> Default for Buttons<T> {
    fn default() -> Self {
        Self {
            held: HashSet::new(),
            pressed: HashSet::new(),
            released: HashSet::new(),
        }
    }
}

impl<T: Copy + Eq + Hash> Buttons<T> {
    /// Key repeat sends more presses for a held key; those are ignored.
    fn set(&mut self, button: T, is_down: bool) {
        if is_down && self.held.insert(button) {
            self.pressed.insert(button);
        }
        if !is_down && self.held.remove(&button) {
            self.released.insert(button);
        }
    }

    fn release_all(&mut self) {
        self.released.extend(self.held.drain());
    }

    fn end_update(&mut self) {
        self.pressed.clear();
        self.released.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_is_seen_by_one_update_only() {
        let mut input = Input::default();
        input.keys.set(KeyCode::KeyW, true);
        assert!(input.key_pressed(KeyCode::KeyW));
        assert!(input.key_held(KeyCode::KeyW));
        input.end_update();
        assert!(!input.key_pressed(KeyCode::KeyW));
        assert!(input.key_held(KeyCode::KeyW));
    }

    #[test]
    fn key_repeat_does_not_press_again() {
        let mut input = Input::default();
        input.keys.set(KeyCode::Space, true);
        input.end_update();
        input.keys.set(KeyCode::Space, true);
        assert!(!input.key_pressed(KeyCode::Space));
    }

    #[test]
    fn a_tap_between_updates_is_still_seen() {
        let mut input = Input::default();
        input.mouse_buttons.set(MouseButton::Left, true);
        input.mouse_buttons.set(MouseButton::Left, false);
        assert!(input.mouse_pressed(MouseButton::Left));
        assert!(input.mouse_released(MouseButton::Left));
        assert!(!input.mouse_held(MouseButton::Left));
    }

    #[test]
    fn losing_focus_releases_held_keys() {
        let mut input = Input::default();
        input.keys.set(KeyCode::KeyA, true);
        input.end_update();
        input.handle_event(&WindowEvent::Focused(false));
        assert!(!input.key_held(KeyCode::KeyA));
        assert!(input.key_released(KeyCode::KeyA));
    }

    #[test]
    fn cursor_is_converted_to_world_units() {
        let mut input = Input::default();
        let camera = Camera::default();
        input.cursor_pixels = Some(Vec2::new(400.0, 300.0));
        input.locate_cursor(&camera, [800, 600]);
        assert_eq!(input.cursor_position(), Some(Vec2::ZERO));
        input.cursor_pixels = None;
        input.locate_cursor(&camera, [800, 600]);
        assert_eq!(input.cursor_position(), None);
    }
}
