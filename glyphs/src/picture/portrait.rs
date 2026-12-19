use bevy::prelude::Entity;

use super::Rect;

/// A thing to show on its own, and from where. It is shown as it is now, its animation
/// included. It may be hidden in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Subject {
    /// What has the `GridRole`.
    pub thing: Entity,
    /// Radians anticlockwise, seen from above. At 0 the thing faces the player.
    pub turn: f32,
    /// Radians that the player looks down.
    pub pitch: f32,
    /// Times the size at which the whole thing fits.
    pub zoom: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedPortrait {
    pub subject: Subject,
    /// In pixels of the screen.
    pub area: Rect,
    /// The part of it that is not scrolled out of view.
    pub visible: Rect,
}
