//! Those who live in the courtyard.

mod dragon;
mod fox;

use bevy::prelude::App;

pub use dragon::spawn_dragon;
pub use fox::spawn_fox;

pub fn plugin(app: &mut App) {
    app.add_plugins(dragon::plugin);
}
