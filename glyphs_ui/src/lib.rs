//! Panels of text over a world of glyphs: health, menus, names over heads. Nothing here
//! touches the GPU.
//!
//! A game describes its panels anew in every frame. They are then laid out in whole
//! cells and painted as characters, which stay on the graphics card until they change.

mod canvas;
mod contents;
mod input;
mod layout;
mod paint;
mod panel;
mod plugin;
mod pointer;
pub mod prelude;
mod stack;
mod state;
#[cfg(test)]
mod tests;
mod text;
mod theme;
mod tree;
mod widgets;

use bevy::ecs::system::SystemParam;
use bevy::prelude::{Res, ResMut};

pub use contents::{Contents, Touch};
pub use glyphs::picture::Ink;
pub use input::{GameCursor, PlayerInput};
pub use panel::{Anchor, Backdrop, Frame, Panel, Place};
pub use plugin::{GlyphUiPlugin, UiSystems};
pub use stack::{Align, Length, Stack};
use state::UiState;
pub use text::Text;
pub use theme::Theme;
pub use widgets::{Meter, Portrait, Sketch};

/// The screen that panels are added to. Take it in a system that runs in `Update`,
/// which is once for every frame. A panel goes when no system adds it any more.
#[derive(SystemParam)]
pub struct Ui<'w> {
    state: ResMut<'w, UiState>,
    input: Res<'w, PlayerInput>,
}

/// What became of a panel in this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    is_closed: bool,
}

impl Shown {
    /// Whether the player closed the panel just now. Stop adding it to make it go.
    pub fn is_closed(&self) -> bool {
        self.is_closed
    }
}

impl Ui<'_> {
    /// Shows a panel for this frame. `fill` puts the widgets in it.
    pub fn panel(&mut self, panel: Panel, fill: impl FnOnce(&mut Contents)) -> Shown {
        let key = panel.key;
        let parent = self.state.tree.add_panel(panel);
        let ink = self.state.theme.text;
        fill(&mut Contents {
            state: &mut self.state,
            parent,
            scope: key,
            ink,
        });
        Shown {
            is_closed: self.state.is_closed(key),
        }
    }

    /// All input, also what panels keep from the game. Use it for keys that open and
    /// close panels.
    pub fn input(&self) -> &PlayerInput {
        &self.input
    }

    /// Changes the inks of all panels from now on.
    pub fn set_theme(&mut self, theme: Theme) {
        self.state.theme = theme;
    }
}
