use std::hash::Hash;

use bevy::math::Vec2;

use super::panel::{Panel, id_of};
use super::stack::{Direction, Length, Stack};
use super::state::UiState;
use super::text::Text;
use super::theme::Theme;
use super::tree::{Arrangement, Kind};
use super::widgets::{Meter, Portrait, Sketch};
use glyphs::picture::Ink;

/// The inside of a panel, a row or a column. Each call adds one more widget to it.
pub struct Contents<'a> {
    pub(super) state: &'a mut UiState,
    /// The node that widgets go into.
    pub(super) parent: usize,
    /// Keeps equal keys in different places apart.
    pub(super) scope: u64,
    /// For text without an ink of its own.
    pub(super) ink: Ink,
}

/// What the player does with something that can be pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Touch {
    stage: Stage,
    dragged: Vec2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Away,
    Hovered,
    Held,
    Clicked,
}

impl Touch {
    /// Under the cursor, or chosen with the keyboard.
    pub fn is_hovered(&self) -> bool {
        self.stage != Stage::Away
    }

    pub fn is_held(&self) -> bool {
        self.stage == Stage::Held
    }

    /// True for one frame, when the player lets go or presses Enter.
    pub fn is_clicked(&self) -> bool {
        self.stage == Stage::Clicked
    }

    /// How far the mouse moved since the last frame while holding this, in pixels.
    /// Use it to turn a portrait or to move a slider.
    pub fn dragged(&self) -> Vec2 {
        self.dragged
    }
}

impl Contents<'_> {
    pub fn theme(&self) -> &Theme {
        &self.state.theme
    }

    /// Text in the ink around it. Pass a `Text` for another ink or to wrap it.
    pub fn text<'t>(&mut self, text: impl Into<Text<'t>>) {
        let text = text.into();
        let words = &mut self.state.tree.words;
        let start = words.len();
        words.push_str(&text.words);
        let kind = Kind::Text {
            words: start..words.len(),
            widest: text.widest,
            ink: text.ink.unwrap_or(self.ink),
        };
        self.add(kind, [Length::Fit; 2]);
    }

    /// Widgets from left to right, with no gaps.
    pub fn row(&mut self, fill: impl FnOnce(&mut Contents)) {
        self.stack(Stack::row(), fill);
    }

    /// Widgets from top to bottom, with no gaps.
    pub fn column(&mut self, fill: impl FnOnce(&mut Contents)) {
        self.stack(Stack::column(), fill);
    }

    /// A row or column with gaps, an alignment or a size.
    pub fn stack(&mut self, stack: Stack, fill: impl FnOnce(&mut Contents)) {
        let node = self.add(Kind::Stack(stack.into()), stack.size);
        fill(&mut self.inside(node, self.scope, self.ink));
    }

    /// A column that the mouse wheel moves when it has more rows than there is room
    /// for. It is as high as the room that others leave, unless the stack says
    /// otherwise. The key keeps its place from one frame to the next.
    pub fn scroll(
        &mut self,
        key: impl Hash,
        stack: Stack,
        fill: impl FnOnce(&mut Contents),
    ) {
        let id = self.state.unique(id_of(&(self.scope, id_of(&key))));
        let arrangement = Arrangement {
            direction: Direction::Column,
            ..stack.into()
        };
        let [width, height] = stack.size;
        let height = match height {
            Length::Fit => Length::FILL,
            chosen => chosen,
        };
        let node = self.add(Kind::Scroll { id, arrangement }, [width, height]);
        fill(&mut self.inside(node, id, self.ink));
    }

    /// Takes up the room that is left, and so pushes what follows to the far side.
    pub fn space(&mut self) {
        self.leader(' ');
    }

    /// Fills the room that is left with a character, as in `Strength ...... 14`.
    pub fn leader(&mut self, character: char) {
        let size = match self.direction() {
            Direction::Row => [Length::FILL, Length::Fit],
            Direction::Column => [Length::Fit, Length::FILL],
        };
        let faint = self.state.theme.faint;
        self.add(Kind::Filler(character, faint), size);
    }

    /// A line across. It joins the panel's frame and other rules that it touches.
    pub fn rule(&mut self) {
        let (across, size) = match self.direction() {
            Direction::Row => (Direction::Column, [Length::Cells(1), Length::FILL]),
            Direction::Column => (Direction::Row, [Length::FILL, Length::Cells(1)]),
        };
        self.add(Kind::Rule(across), size);
    }

    pub fn meter(&mut self, meter: Meter) {
        self.add(Kind::Meter(meter), [meter.width, Length::Fit]);
    }

    /// A thing in 3D, drawn in glyphs.
    pub fn portrait(&mut self, portrait: Portrait) {
        self.add(Kind::Portrait(portrait), portrait.size);
    }

    pub fn sketch(&mut self, sketch: &Sketch) {
        let sketched = &mut self.state.tree.sketched;
        let first_cell = sketched.len();
        sketched.extend(&sketch.cells);
        let size = sketch.extent();
        self.add(Kind::Sketch { first_cell, size }, [Length::Fit; 2]);
    }

    /// `[ Like this ]`
    pub fn button(&mut self, label: &str) -> Touch {
        self.pressable(label, |ui, _| ui.text(format!("[ {label} ]")))
    }

    /// `[x] Like this`. A click changes the value.
    pub fn toggle(&mut self, label: &str, is_on: &mut bool) -> Touch {
        let shown = *is_on;
        let touch = self.pressable(label, |ui, _| {
            let mark = if shown { 'x' } else { ' ' };
            ui.text(format!("[{mark}] {label}"));
        });
        *is_on ^= touch.is_clicked();
        touch
    }

    /// A column of widgets that can be pressed as one. Its text lights up under the
    /// cursor. The key has to be another one for each neighbour, such as the number of
    /// an item, so that a press stays with it when the list changes.
    pub fn pressable(
        &mut self,
        key: impl Hash,
        fill: impl FnOnce(&mut Contents, Touch),
    ) -> Touch {
        let id = self.state.unique(id_of(&(self.scope, id_of(&key))));
        let touch = self.state.touch(id);
        let stack = Stack::column();
        let node = self.add(Kind::Stack(stack.into()), stack.size);
        self.state.tree.nodes[node].press = Some(id);
        let ink = match touch.is_hovered() {
            true => self.state.theme.hot,
            false => self.state.theme.button,
        };
        fill(&mut self.inside(node, id, ink), touch);
        touch
    }

    /// A small panel beside the cursor, over everything else. Add it while something
    /// is hovered.
    pub fn tip(&mut self, fill: impl FnOnce(&mut Contents)) {
        let root = self.state.tree.add_panel(Panel::tip());
        let ink = self.state.theme.text;
        fill(&mut self.inside(root, id_of("tip"), ink));
    }

    fn direction(&self) -> Direction {
        let arrangement = self.state.tree.nodes[self.parent].arrangement();
        arrangement.map_or(Direction::Column, |how| how.direction)
    }

    fn add(&mut self, kind: Kind, size: [Length; 2]) -> usize {
        self.state.tree.add(self.parent, kind, size)
    }

    fn inside(&mut self, parent: usize, scope: u64, ink: Ink) -> Contents<'_> {
        Contents {
            state: self.state,
            parent,
            scope,
            ink,
        }
    }
}

impl UiState {
    fn touch(&self, id: u64) -> Touch {
        let pointer = &self.pointer;
        let is_held = pointer.is_held(id);
        let stage = match () {
            _ if pointer.clicked == Some(id) => Stage::Clicked,
            _ if is_held => Stage::Held,
            _ if pointer.hot == Some(id) => Stage::Hovered,
            _ => Stage::Away,
        };
        Touch {
            stage,
            dragged: match is_held {
                true => pointer.travelled,
                false => Vec2::ZERO,
            },
        }
    }
}
