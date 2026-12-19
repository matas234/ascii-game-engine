use std::hash::{DefaultHasher, Hash, Hasher};

use glam::{IVec2, Vec3, ivec2};

use super::stack::Length;
use super::theme::Ink;
use crate::glyph::CellSize;

/// A rectangle of text over the world. Everything in it stands on one grid of cells,
/// as in a terminal.
///
/// Start from `hud`, `window` or `menu`, which differ in what they do with the mouse
/// and the keyboard.
#[derive(Clone, Debug)]
pub struct Panel {
    pub(super) key: u64,
    pub(super) role: PanelRole,
    pub(super) title: Option<String>,
    pub(super) place: Place,
    pub(super) shift: IVec2,
    pub(super) letters: CellSize,
    pub(super) frame: Frame,
    pub(super) frame_ink: Option<Ink>,
    pub(super) backdrop: Backdrop,
    pub(super) size: [Length; 2],
    pub(super) gap: u16,
    pub(super) is_closable: bool,
}

/// Later ones lie on top.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum PanelRole {
    Hud,
    Window,
    Menu,
    Tip,
}

/// Where a panel is. Only panels that stay on the screen can be dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    Fixed(Anchor),
    /// Starts here, and goes where the player drags it.
    Draggable(Anchor),
    /// Centred above a point in the world, such as a name over a head.
    Above(Vec3),
    Cursor,
}

/// A side, a corner or the middle of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    TopLeft,
    Top,
    TopRight,
    Left,
    Middle,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl Anchor {
    /// How far along the screen it is: 0, 1 or 2 halves.
    fn halves(self) -> IVec2 {
        let number = self as i32;
        ivec2(number % 3, number / 3)
    }

    /// The corner of something this big inside something larger.
    pub(super) fn corner(self, size: IVec2, room: IVec2) -> IVec2 {
        (room - size) * self.halves() / 2
    }
}

/// The line around a panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Frame {
    None,
    /// `┌─┐`
    #[default]
    Single,
    /// `╔═╗`
    Double,
    /// `┏━┓`
    Heavy,
    /// `+-+`
    Ascii,
}

/// What a panel does to the world behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Backdrop {
    /// The world shows between the letters.
    Clear,
    /// This share of the world's light comes through.
    Dimmed(f32),
    /// Nothing comes through, except the soft glow of lamps right beside it.
    Opaque,
}

impl Backdrop {
    pub(super) fn light(self) -> f32 {
        match self {
            Self::Clear => 1.0,
            Self::Dimmed(light) => light.clamp(0.0, 1.0),
            Self::Opaque => 0.0,
        }
    }
}

impl Panel {
    /// Text that lies over the world, such as health or a name over a head. Clicks go
    /// through to the game, except on buttons. The key tells panels apart.
    pub fn hud(key: impl Hash) -> Self {
        let place = Place::Fixed(Anchor::TopLeft);
        Self {
            frame: Frame::None,
            backdrop: Backdrop::Clear,
            ..Self::new(id_of(&key), PanelRole::Hud, place)
        }
    }

    /// A framed panel that keeps the mouse to itself while the game goes on around it.
    /// The player can drag it. Its title is also its key.
    pub fn window(title: impl Into<String>) -> Self {
        let place = Place::Draggable(Anchor::Middle);
        Self::titled(title.into(), PanelRole::Window, place)
    }

    /// A framed panel that takes the mouse and the keyboard from the game. Arrow keys
    /// and Tab move between its buttons, Enter and Space press them.
    pub fn menu(title: impl Into<String>) -> Self {
        let place = Place::Fixed(Anchor::Middle);
        Self::titled(title.into(), PanelRole::Menu, place)
    }

    pub(super) fn tip() -> Self {
        Self::new(id_of("tip"), PanelRole::Tip, Place::Cursor)
    }

    fn titled(title: String, role: PanelRole, place: Place) -> Self {
        Self {
            title: Some(title.clone()),
            ..Self::new(id_of(&title), role, place)
        }
    }

    fn new(key: u64, role: PanelRole, place: Place) -> Self {
        Self {
            key,
            role,
            title: None,
            place,
            shift: IVec2::ZERO,
            letters: CellSize::Regular,
            frame: Frame::Single,
            frame_ink: None,
            backdrop: Backdrop::Opaque,
            size: [Length::Fit; 2],
            gap: 0,
            is_closable: false,
        }
    }

    /// Tells the panel apart from others by something else than its title, such as
    /// when the title changes.
    pub fn keyed(self, key: impl Hash) -> Self {
        Self {
            key: id_of(&key),
            ..self
        }
    }

    /// Keeps the panel at a side of the screen.
    pub fn fixed(self, anchor: Anchor) -> Self {
        self.placed(Place::Fixed(anchor))
    }

    /// Lets the player drag the panel from here. It stays where they left it, also
    /// when it is hidden for a while.
    pub fn draggable(self, anchor: Anchor) -> Self {
        self.placed(Place::Draggable(anchor))
    }

    /// Centres the panel above a point in the world.
    pub fn above(self, point: Vec3) -> Self {
        self.placed(Place::Above(point))
    }

    pub fn placed(self, place: Place) -> Self {
        Self { place, ..self }
    }

    /// Moves the panel by some cells, right and down.
    pub fn shifted(self, right: i32, down: i32) -> Self {
        Self {
            shift: ivec2(right, down),
            ..self
        }
    }

    /// How big the characters are, and with them the cells that lengths count.
    pub fn letters(self, letters: CellSize) -> Self {
        Self { letters, ..self }
    }

    pub fn framed(self, frame: Frame) -> Self {
        Self { frame, ..self }
    }

    /// Draws the frame in another ink than the theme's.
    pub fn frame_ink(self, ink: Ink) -> Self {
        Self {
            frame_ink: Some(ink),
            ..self
        }
    }

    pub fn backdrop(self, backdrop: Backdrop) -> Self {
        Self { backdrop, ..self }
    }

    /// The whole panel's width, frame included.
    pub fn wide(mut self, width: impl Into<Length>) -> Self {
        self.size[0] = width.into();
        self
    }

    /// The whole panel's height, frame included.
    pub fn high(mut self, height: impl Into<Length>) -> Self {
        self.size[1] = height.into();
        self
    }

    /// Leaves empty rows between the panel's widgets.
    pub fn gap(self, gap: u16) -> Self {
        Self { gap, ..self }
    }

    /// Adds an `[x]` to the frame, and lets Escape close the topmost such panel. See
    /// `Shown::is_closed`.
    pub fn closable(self) -> Self {
        Self {
            is_closable: true,
            ..self
        }
    }

    /// Empty cells between the panel's edge and its contents on each side.
    pub(super) fn padding(&self) -> IVec2 {
        match self.frame {
            Frame::None => IVec2::ZERO,
            _ => ivec2(2, 1),
        }
    }

    pub(super) fn is_draggable(&self) -> bool {
        matches!(self.place, Place::Draggable(_))
    }
}

/// A number for a key. The same key gives the same number in every update.
pub(super) fn id_of(key: &(impl Hash + ?Sized)) -> u64 {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_reach_every_corner() {
        let corner = |anchor: Anchor| anchor.corner(ivec2(20, 10), ivec2(100, 50));
        assert_eq!(corner(Anchor::TopLeft), ivec2(0, 0));
        assert_eq!(corner(Anchor::Middle), ivec2(40, 20));
        assert_eq!(corner(Anchor::Right), ivec2(80, 20));
        assert_eq!(corner(Anchor::BottomLeft), ivec2(0, 40));
    }
}
