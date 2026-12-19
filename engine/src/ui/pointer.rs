//! Decides who the mouse and the keyboard belong to: a widget, a panel or the game.

use std::collections::HashMap;
use std::ops::Range;

use glam::{IVec2, Vec2, Vec3};

use super::panel::{PanelRole, id_of};
use super::picture::Mark;
use super::rect::Rect;
use crate::app::{Input, KeyCode, MouseButton, Taken, TakenKeys};
use crate::scene::View;

const ROWS_PER_SCROLLED_LINE: f32 = 2.0;

/// A panel as the player saw it last, the lowest first.
pub(super) struct ShownPanel {
    pub key: u64,
    pub role: PanelRole,
    pub area: Rect,
    /// Its part of the picture.
    pub part: Range<Mark>,
    pub follows: Follows,
    pub is_closable: bool,
    pub buttons: Vec<Button>,
    /// What scrolls, and where.
    pub scrolls: Vec<(u64, Rect)>,
}

impl ShownPanel {
    pub fn shift(&mut self, by: IVec2) {
        self.area = self.area.shifted(by);
        for button in &mut self.buttons {
            button.area = button.area.shifted(by);
        }
        for (_, area) in &mut self.scrolls {
            *area = area.shifted(by);
        }
    }
}

/// What moves a panel in the frames between two updates.
#[derive(Clone, Copy)]
pub(super) enum Follows {
    Nothing,
    Cursor(Track),
    World(Pinned),
}

/// Stands above a point in the world, which glides there from where it was.
#[derive(Clone, Copy)]
pub(super) struct Pinned {
    pub last: Vec3,
    pub point: Vec3,
    /// Pixels from the point to the panel's top left corner.
    pub offset: IVec2,
}

impl Pinned {
    pub fn corner(&self, view: &View, between: f32) -> IVec2 {
        let point = self.last + (self.point - self.last) * between;
        view.to_pixels(point).round().as_ivec2() + self.offset
    }
}

/// Where the top left corner of a dragged panel can be, in pixels.
#[derive(Clone, Copy)]
pub(super) struct Track {
    pub start: IVec2,
    pub first: IVec2,
    pub last: IVec2,
}

impl Track {
    pub fn corner(&self, moved: IVec2) -> IVec2 {
        (self.start + moved).min(self.last).max(self.first)
    }
}

pub(super) struct Button {
    pub id: u64,
    /// Empty if it is scrolled out of view.
    pub area: Rect,
    /// What has to scroll by how many rows to bring it into view.
    pub reveal: Option<(u64, i32)>,
}

/// What the mouse was pressed on and still holds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Hold {
    #[default]
    Nothing,
    Button(u64),
    /// The cursor when the panel was grabbed, and how far it had been moved by then.
    Panel {
        key: u64,
        from: Vec2,
        moved: IVec2,
    },
    World,
}

/// What is under the cursor.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    Button {
        id: u64,
        panel: usize,
    },
    Panel(usize),
    /// Kept from the game by a menu.
    Nothing,
    World,
}

#[derive(Default)]
pub(super) struct Pointer {
    pub cursor: Option<Vec2>,
    /// The button under the cursor or chosen with the keyboard.
    pub hot: Option<u64>,
    pub clicked: Option<u64>,
    /// How far the cursor moved since the last update, in pixels.
    pub travelled: Vec2,
    /// The panel pressed in this update, which comes to the top.
    pub raised: Option<u64>,
    hold: Hold,
}

/// What the player changed about panels. It lasts while they are hidden.
#[derive(Default)]
pub(super) struct Arranged {
    /// Pixels from where a panel starts. Whole cells, unless it is being dragged.
    pub moved: HashMap<u64, IVec2>,
    /// Rows above the view.
    pub scrolled: HashMap<u64, i32>,
}

/// The button that closes a panel.
pub(super) fn close_button(panel: u64) -> u64 {
    id_of(&(panel, "close"))
}

impl Pointer {
    pub fn is_held(&self, button: u64) -> bool {
        self.hold == Hold::Button(button)
    }

    pub fn is_dragging(&self, panel: u64) -> bool {
        matches!(self.hold, Hold::Panel { key, .. } if key == panel)
    }

    /// The held panel, and how far from its start the cursor has pulled it.
    pub fn dragged(&self, cursor: Option<Vec2>) -> Option<(u64, IVec2)> {
        match (self.hold, cursor) {
            (Hold::Panel { key, from, moved }, Some(cursor)) => {
                Some((key, moved + (cursor - from).round().as_ivec2()))
            }
            _ => None,
        }
    }

    /// Takes the part of the input that is meant for panels, and tells which.
    pub fn take(
        &mut self,
        input: &Input,
        shown: &[ShownPanel],
        arranged: &mut Arranged,
    ) -> Taken {
        let has_moved = self.cursor != input.cursor();
        let travelled = input
            .cursor()
            .zip(self.cursor)
            .map(|(now, then)| now - then);
        self.travelled = travelled.unwrap_or_default();
        self.cursor = input.cursor().or(self.cursor);
        self.clicked = None;
        self.raised = None;
        let target = input.cursor().map_or(Target::World, |at| target(shown, at));
        let was_held = self.hold;
        self.press(input, target, shown, arranged);
        self.drag(shown, arranged);
        self.scroll(input, shown, arranged);
        let menu = shown.last().filter(|panel| panel.role == PanelRole::Menu);
        self.point(target, has_moved, menu);
        if let Some(menu) = menu {
            self.navigate(input, menu, arranged);
        }
        let is_escaping = self.escape(input, shown);
        self.release(input, target);
        Taken {
            pointer: match was_held {
                Hold::World => false,
                Hold::Nothing => target != Target::World,
                Hold::Button(_) | Hold::Panel { .. } => true,
            },
            keys: match is_escaping {
                _ if menu.is_some() => TakenKeys::All,
                true => TakenKeys::Only(KeyCode::Escape),
                false => TakenKeys::None,
            },
        }
    }

    fn press(
        &mut self,
        input: &Input,
        target: Target,
        shown: &[ShownPanel],
        arranged: &Arranged,
    ) {
        if self.hold != Hold::Nothing {
            return;
        }
        if target == Target::World && is_any_pressed(input) {
            self.hold = Hold::World;
        }
        if !input.button_pressed(MouseButton::Left) {
            return;
        }
        match target {
            Target::Button { id, panel } => {
                self.raised = Some(shown[panel].key);
                self.hold = Hold::Button(id);
            }
            Target::Panel(panel) => {
                let key = shown[panel].key;
                self.raised = Some(key);
                if let Follows::Cursor(_) = shown[panel].follows {
                    let from = self.cursor.unwrap_or_default();
                    let moved = arranged.moved.get(&key).copied().unwrap_or_default();
                    self.hold = Hold::Panel { key, from, moved };
                }
            }
            Target::Nothing | Target::World => {}
        }
    }

    fn drag(&self, shown: &[ShownPanel], arranged: &mut Arranged) {
        let Some((key, moved)) = self.dragged(self.cursor) else {
            return;
        };
        if shown.iter().any(|panel| panel.key == key) {
            arranged.moved.insert(key, moved);
        }
    }

    fn scroll(&self, input: &Input, shown: &[ShownPanel], arranged: &mut Arranged) {
        let Some(cursor) = input.cursor() else {
            return;
        };
        let over = shown.iter().rev().find(|panel| panel.area.is_under(cursor));
        let mut scrolls = over
            .into_iter()
            .flat_map(|panel| panel.scrolls.iter().rev());
        if let Some((id, _)) = scrolls.find(|(_, area)| area.is_under(cursor)) {
            let rows = (input.scroll() * ROWS_PER_SCROLLED_LINE).round() as i32;
            *arranged.scrolled.entry(*id).or_default() -= rows;
        }
    }

    /// In a menu, a still mouse does not take over from the keyboard.
    fn point(&mut self, target: Target, has_moved: bool, menu: Option<&ShownPanel>) {
        let under_cursor = match target {
            Target::Button { id, .. } => Some(id),
            _ => None,
        };
        let is_chosen = menu.is_some_and(|menu| {
            let mut buttons = menu.buttons.iter();
            buttons.any(|button| Some(button.id) == self.hot)
        });
        self.hot = match self.hold {
            Hold::Button(id) => Some(id),
            Hold::Panel { .. } | Hold::World => None,
            Hold::Nothing if is_chosen && !has_moved => self.hot,
            Hold::Nothing => under_cursor,
        };
    }

    fn navigate(&mut self, input: &Input, menu: &ShownPanel, arranged: &mut Arranged) {
        use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Enter, Space, Tab};
        let is_pressed =
            |keys: &[KeyCode]| keys.iter().any(|&key| input.key_pressed(key));
        let count = menu.buttons.len();
        let at = menu.buttons.iter().position(|b| Some(b.id) == self.hot);
        let chosen = if is_pressed(&[ArrowDown, ArrowRight, Tab]) {
            at.map_or(0, |at| at + 1)
        } else if is_pressed(&[ArrowUp, ArrowLeft]) {
            at.unwrap_or(0) + count.saturating_sub(1)
        } else {
            if is_pressed(&[Enter, Space]) {
                self.clicked = at.and(self.hot);
            }
            return;
        };
        let Some(button) = menu.buttons.get(chosen % count.max(1)) else {
            return;
        };
        self.hot = Some(button.id);
        if let Some((scroll, rows)) = button.reveal {
            *arranged.scrolled.entry(scroll).or_default() += rows;
        }
    }

    fn escape(&mut self, input: &Input, shown: &[ShownPanel]) -> bool {
        // A menu that cannot be closed also protects what lies below it.
        let mut panels = shown.iter().rev();
        let top =
            panels.find(|panel| panel.is_closable || panel.role == PanelRole::Menu);
        let Some(top) = top.filter(|panel| panel.is_closable) else {
            return false;
        };
        let is_escaping = input.key_pressed(KeyCode::Escape);
        if is_escaping {
            self.clicked = Some(close_button(top.key));
        }
        is_escaping
    }

    fn release(&mut self, input: &Input, target: Target) {
        let is_released = !input.button_held(MouseButton::Left);
        match self.hold {
            Hold::Nothing => {}
            Hold::World => {
                let held = [MouseButton::Right, MouseButton::Middle];
                let is_free = !held.iter().any(|&button| input.button_held(button));
                if is_released && is_free {
                    self.hold = Hold::Nothing;
                }
            }
            Hold::Button(held) if is_released => {
                if matches!(target, Target::Button { id, .. } if id == held) {
                    self.clicked = Some(held);
                }
                self.hold = Hold::Nothing;
            }
            Hold::Panel { .. } if is_released => self.hold = Hold::Nothing,
            Hold::Button(_) | Hold::Panel { .. } => {}
        }
    }
}

fn is_any_pressed(input: &Input) -> bool {
    let buttons = [MouseButton::Left, MouseButton::Right, MouseButton::Middle];
    buttons.iter().any(|&button| input.button_pressed(button))
}

fn target(shown: &[ShownPanel], cursor: Vec2) -> Target {
    let panels = shown.iter().enumerate().rev();
    let mut targets = panels.filter_map(|(number, panel)| {
        let mut buttons = panel.buttons.iter().rev();
        if let Some(button) = buttons.find(|button| button.area.is_under(cursor)) {
            let (id, panel) = (button.id, number);
            return Some(Target::Button { id, panel });
        }
        let is_over = panel.area.is_under(cursor);
        match panel.role {
            PanelRole::Window | PanelRole::Menu if is_over => {
                Some(Target::Panel(number))
            }
            PanelRole::Menu => Some(Target::Nothing),
            PanelRole::Hud | PanelRole::Window | PanelRole::Tip => None,
        }
    });
    targets.next().unwrap_or(Target::World)
}
