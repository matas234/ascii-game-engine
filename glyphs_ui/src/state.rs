use std::collections::HashMap;

use bevy::math::{IVec2, ivec2};
use bevy::prelude::Resource;
use glyphs::scene::View;

use super::canvas::Canvas;
use super::input::{PlayerInput, Taken};
use super::layout;
use super::paint::{Painter, close_area};
use super::panel::{Anchor, Panel, PanelRole, Place};
use super::pointer::{Arranged, Button, Pinned, Pointer, ShownPanel, close_button};
use super::theme::Theme;
use super::tree::{Kind, Node, Tree, TreePanel};
use glyphs::picture::{PlacedPortrait, Rect, UiGlyph, UiPicture};

/// Everything about the panels that lasts from one frame to the next.
#[derive(Default, Resource)]
pub(crate) struct UiState {
    pub(super) theme: Theme,
    pub(super) tree: Tree,
    pub(super) pointer: Pointer,
    /// How often each id came up in this frame.
    ids: HashMap<u64, u32>,
    arranged: Arranged,
    shown: Vec<ShownPanel>,
    /// Higher for panels that were opened or pressed later.
    heights: HashMap<u64, u64>,
    raises: u64,
    canvas: Canvas,
    last_picture: UiPicture,
}

/// The screen as a grid of cells. What does not fill a cell is split between the sides.
#[derive(Clone, Copy)]
struct Grid {
    cell: IVec2,
    corner: IVec2,
    room: IVec2,
}

impl Grid {
    fn of(panel: &Panel, screen: IVec2) -> Self {
        let [width, height] = panel.letters.pixels();
        let cell = ivec2(width as i32, height as i32);
        let room = screen / cell;
        Self {
            cell,
            corner: (screen - room * cell) / 2,
            room,
        }
    }

    fn in_pixels(&self, cells: IVec2) -> IVec2 {
        self.corner + cells * self.cell
    }

    fn snapped(&self, pixels: IVec2) -> IVec2 {
        let cells = (pixels.as_vec2() / self.cell.as_vec2()).round();
        cells.as_ivec2() * self.cell
    }
}

impl UiState {
    /// Takes the input that is meant for the panels on the screen.
    pub fn take_input(&mut self, input: &PlayerInput) -> Taken {
        let taken = self.pointer.take(input, &self.shown, &mut self.arranged);
        if let Some(key) = self.pointer.raised {
            self.raise(key);
        }
        taken
    }

    /// The fixed update is about to move things, so panels glide from where they are.
    pub fn remember_points(&mut self) {
        let pinned = self.shown.iter_mut().filter_map(|it| it.pinned.as_mut());
        pinned.for_each(|pinned| pinned.last = pinned.point);
    }

    pub fn begin(&mut self) {
        self.tree.clear();
        self.ids.clear();
    }

    /// Places and draws the panels added since `begin`, `between` the last two fixed
    /// updates.
    pub fn finish(&mut self, view: &View, between: f32, picture: &mut UiPicture) {
        let screen = view.size.map(|side| side as i32).into();
        let grid_of = |panel: &Panel| Grid::of(panel, screen);
        let panels = self.tree.panels.iter();
        let rooms: Vec<IVec2> = panels.map(|p| grid_of(&p.panel).room).collect();
        layout::lay_out(&mut self.tree, &rooms);
        layout::scroll(&mut self.tree, &mut self.arranged.scrolled);
        std::mem::swap(picture, &mut self.last_picture);
        picture.clear();
        let order = self.order();
        let before = std::mem::take(&mut self.shown);
        for number in order {
            let grid = grid_of(&self.tree.panels[number].panel);
            let pinned = self.pinned(number, &before);
            let above = pinned.map(|pinned| pinned.pixel(view, between));
            if let Some(corner) = self.corner(number, &grid, screen, above) {
                self.show(number, corner, grid.cell, picture);
                let shown = self.shown_panel(number, corner, grid.cell, pinned);
                self.shown.push(shown);
            }
        }
        let last = &self.last_picture;
        let is_same = picture.glyphs == last.glyphs && picture.shades == last.shades;
        picture.revision = last.revision + u64::from(!is_same);
    }

    /// The id itself, or another one if it came up before in this frame.
    pub(super) fn unique(&mut self, id: u64) -> u64 {
        let count = self.ids.entry(id).or_default();
        *count += 1;
        match *count {
            1 => id,
            again => super::panel::id_of(&(id, again)),
        }
    }

    pub(super) fn is_closed(&self, panel: u64) -> bool {
        self.pointer.clicked == Some(close_button(panel))
    }

    fn raise(&mut self, key: u64) {
        self.raises += 1;
        self.heights.insert(key, self.raises);
    }

    /// The panels from the lowest to the topmost one. New ones open on top.
    fn order(&mut self) -> Vec<usize> {
        let keys: Vec<u64> = self.tree.panels.iter().map(|p| p.panel.key).collect();
        for key in &keys {
            if !self.shown.iter().any(|shown| shown.key == *key) {
                self.raise(*key);
            }
        }
        let mut order: Vec<usize> = (0..keys.len()).collect();
        order.sort_by_key(|&number| {
            let role = self.tree.panels[number].panel.role;
            let height = match role {
                PanelRole::Window | PanelRole::Menu => self.heights.get(&keys[number]),
                PanelRole::Hud | PanelRole::Tip => None,
            };
            (role, height)
        });
        order
    }

    /// The point that a panel stands above. `before` has the panels of the last frame.
    fn pinned(&self, number: usize, before: &[ShownPanel]) -> Option<Pinned> {
        let panel = &self.tree.panels[number].panel;
        let Place::Above(point) = panel.place else {
            return None;
        };
        let last = before.iter().find(|last| last.key == panel.key);
        let last = last.and_then(|last| last.pinned);
        Some(Pinned {
            last: last.map_or(point, |last| last.last),
            point,
        })
    }

    /// The pixel of a panel's top left corner. `None` for a panel at the cursor when
    /// there is no cursor. `above` is the pixel that it may stand above.
    fn corner(
        &mut self,
        number: usize,
        grid: &Grid,
        screen: IVec2,
        above: Option<IVec2>,
    ) -> Option<IVec2> {
        let TreePanel { panel, root } = &self.tree.panels[number];
        let size = self.tree.nodes[*root].area.size();
        let start = |anchor: Anchor| {
            grid.in_pixels(anchor.corner(size, grid.room) + panel.shift)
        };
        match panel.place {
            Place::Fixed(anchor) => Some(start(anchor)),
            Place::Draggable(anchor) => {
                Some(self.dragged_corner(panel.key, start(anchor), size, grid))
            }
            Place::Above(_) => {
                let up = ivec2(size.x * grid.cell.x / 2, size.y * grid.cell.y);
                Some(above? + panel.shift * grid.cell - up)
            }
            Place::Cursor => {
                let cursor = self.pointer.cursor?.as_ivec2();
                let beside = cursor + (panel.shift + 1) * grid.cell;
                let last = screen - size * grid.cell;
                Some(beside.min(last).max(IVec2::ZERO))
            }
        }
    }

    fn dragged_corner(
        &mut self,
        key: u64,
        start: IVec2,
        size: IVec2,
        grid: &Grid,
    ) -> IVec2 {
        let moved = self.arranged.moved.entry(key).or_default();
        if !self.pointer.is_dragging(key) {
            *moved = grid.snapped(*moved);
        }
        let last = grid.in_pixels(grid.room - size);
        let corner = (start + *moved).min(last).max(grid.corner);
        *moved = corner - start;
        corner
    }

    fn show(
        &mut self,
        number: usize,
        corner: IVec2,
        cell: IVec2,
        picture: &mut UiPicture,
    ) {
        let TreePanel { panel, root } = &self.tree.panels[number];
        let light = panel.backdrop.light();
        if light < 1.0 {
            let area = self.tree.nodes[*root].area.in_pixels(corner, cell);
            picture.add_shade(area, light);
        }
        self.show_portraits(number, corner, cell, picture);
        self.show_characters(number, corner, cell, picture);
    }

    fn show_portraits(
        &self,
        number: usize,
        corner: IVec2,
        cell: IVec2,
        picture: &mut UiPicture,
    ) {
        let nodes = self.tree.nodes.iter().filter(|node| node.panel == number);
        let portraits = nodes.filter_map(|node| match node.kind {
            Kind::Portrait(portrait) => Some((portrait, node)),
            _ => None,
        });
        for (portrait, node) in portraits {
            let visible = node.area.overlap(&node.clip);
            if !visible.is_empty() {
                picture.add_portrait(PlacedPortrait {
                    subject: portrait.subject,
                    area: node.area.in_pixels(corner, cell),
                    visible: visible.in_pixels(corner, cell),
                });
            }
        }
    }

    fn show_characters(
        &mut self,
        number: usize,
        corner: IVec2,
        cell: IVec2,
        picture: &mut UiPicture,
    ) {
        let panel = &self.tree.panels[number].panel;
        let is_closing = self.pointer.hot == Some(close_button(panel.key));
        let mut painter = Painter {
            tree: &self.tree,
            theme: &self.theme,
            canvas: &mut self.canvas,
        };
        painter.paint(number, is_closing);
        let glyphs = self.canvas.inked().map(|(at, character, ink)| UiGlyph {
            character,
            size: panel.letters,
            position: (corner + at * cell + cell / 2).as_vec2(),
            ink,
        });
        picture.add_glyphs(glyphs);
    }

    fn shown_panel(
        &self,
        number: usize,
        corner: IVec2,
        cell: IVec2,
        pinned: Option<Pinned>,
    ) -> ShownPanel {
        let panel = &self.tree.panels[number].panel;
        let area = self.tree.nodes[self.tree.panels[number].root].area;
        let in_pixels = |area: Rect| area.in_pixels(corner, cell);
        let nodes = || self.tree.nodes.iter().filter(|node| node.panel == number);
        let close = panel.is_closable.then(|| Button {
            id: close_button(panel.key),
            area: in_pixels(close_area(area.size().x)),
            reveal: None,
        });
        let buttons = nodes().filter_map(|node| {
            Some(Button {
                id: node.press?,
                area: in_pixels(node.area.overlap(&node.clip)),
                reveal: self.reveal(node),
            })
        });
        let scrolls = nodes().filter_map(|node| match node.kind {
            Kind::Scroll { id, .. } => Some((id, in_pixels(node.area))),
            _ => None,
        });
        ShownPanel {
            key: panel.key,
            role: panel.role,
            area: in_pixels(area),
            pinned,
            is_draggable: matches!(panel.place, Place::Draggable(_)),
            is_closable: panel.is_closable,
            buttons: buttons.chain(close).collect(),
            scrolls: scrolls.collect(),
        }
    }

    /// The nearest thing around a node that scrolls, and the rows it has to move by to
    /// show the node.
    fn reveal(&self, node: &Node) -> Option<(u64, i32)> {
        let parent = |node: &&Node| node.parent.map(|parent| &self.tree.nodes[parent]);
        let mut around = std::iter::successors(parent(&node), parent);
        around.find_map(|around| match around.kind {
            Kind::Scroll { id, .. } => {
                let above = (node.area.low.y - around.area.low.y).min(0);
                let below = (node.area.high.y - around.area.high.y).max(0);
                Some((id, above + below))
            }
            _ => None,
        })
    }
}

#[cfg(test)]
impl UiState {
    /// What the last painted panel looks like in a terminal.
    pub fn rows(&self) -> Vec<String> {
        self.canvas.rows()
    }
}
