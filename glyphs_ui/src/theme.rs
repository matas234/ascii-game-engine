use bevy::math::{Vec3, vec3};
use glyphs::picture::Ink;

/// The inks of everything that is not given one of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub text: Ink,
    /// What should stay in the background, such as the dots of a leader.
    pub faint: Ink,
    pub title: Ink,
    pub frame: Ink,
    pub button: Ink,
    /// Buttons under the cursor, or chosen with the keyboard.
    pub hot: Ink,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            text: Ink::new(Vec3::splat(0.62)),
            faint: Ink::new(Vec3::splat(0.13)),
            title: Ink::new(vec3(1.0, 0.82, 0.5)),
            frame: Ink::new(Vec3::splat(0.3)),
            button: Ink::new(vec3(0.75, 0.62, 0.4)),
            hot: Ink::new(vec3(1.0, 0.85, 0.55)).glowing(0.35),
        }
    }
}
