//! Panels of text over the world: health, menus, names over heads. Nothing here
//! touches the GPU.
//!
//! A game describes its panels anew in every update. They are then laid out in whole
//! cells and painted as characters, which stay on the graphics card until they change.

mod canvas;
mod contents;
mod layout;
mod paint;
mod panel;
mod picture;
mod pointer;
mod rect;
mod stack;
mod state;
#[cfg(test)]
mod tests;
mod text;
mod theme;
mod tree;
mod widgets;

use crate::app::Input;

pub use contents::{Contents, Touch};
pub use panel::{Anchor, Backdrop, Frame, Panel, Place};
pub(crate) use picture::{PlacedPortrait, Shade, Step, UiGlyph, UiPicture};
pub(crate) use rect::Rect;
pub use stack::{Align, Length, Stack};
pub(crate) use state::UiState;
pub use text::Text;
pub use theme::{Ink, Theme};
pub use widgets::{Meter, Portrait, Sketch};

/// The screen that panels are added to. See `Game::ui`.
pub struct Ui<'a> {
    state: &'a mut UiState,
    input: &'a Input,
}

/// What became of a panel in this update.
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

impl<'a> Ui<'a> {
    pub(crate) fn new(state: &'a mut UiState, input: &'a Input) -> Self {
        Self { state, input }
    }

    /// Shows a panel for this update. `fill` puts the widgets in it.
    pub fn panel(&mut self, panel: Panel, fill: impl FnOnce(&mut Contents)) -> Shown {
        let key = panel.key;
        let parent = self.state.tree.add_panel(panel);
        let ink = self.state.theme.text;
        fill(&mut Contents {
            state: self.state,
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
    pub fn input(&self) -> &Input {
        self.input
    }

    /// Changes the inks of all panels from now on.
    pub fn set_theme(&mut self, theme: Theme) {
        self.state.theme = theme;
    }
}
