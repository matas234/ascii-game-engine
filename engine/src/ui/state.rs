use std::collections::HashMap;
use std::ops::Range;

use glam::{IVec2, Vec2, ivec2};

use super::canvas::Canvas;
use super::layout;
use super::paint::{Painter, close_area};
use super::panel::{Anchor, Panel, PanelRole, Place};
use super::picture::{Mark, PlacedPortrait, UiGlyph, UiPicture};
use super::pointer::{
    Arranged, Button, Follows, Pinned, Pointer, ShownPanel, Track, close_button,
};
use super::rect::Rect;
use super::theme::Theme;
use super::tree::{Kind, Node, Tree, TreePanel};
use crate::app::{Input, Taken};
use crate::scene::{Camera, View};

/// Everything about the panels that lasts from one update to the next.
#[derive(Default)]
pub(crate) struct UiState {
    pub(super) theme: Theme,
    pub(super) tree: Tree,
    pub(super) pointer: Pointer,
    /// How often each id came up in this update.
    ids: HashMap<u64, u32>,
    arranged: Arranged,
    shown: Vec<ShownPanel>,
    /// Higher for panels that were opened or pressed later.
    heights: HashMap<u64, u64>,
    raises: u64,
    canvas: Canvas,
    picture: UiPicture,
    last_picture: UiPicture,
    revision: u64,
}

/// The screen as a grid of cells. What does not fill a cell is split between the sides.
#[derive(Clone, Copy)]
struct Grid {
    cell: IVec2,
    corner: IVec2,
    room: IVec2,
}

/// Where a panel goes, as the pixel of its top left corner.
struct Spot {
    corner: IVec2,
    follows: Follows,
}

impl Spot {
    fn still(corner: IVec2) -> Self {
        Self {
            corner,
            follows: Follows::Nothing,
        }
    }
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
    /// What to draw, as of the last update.
    pub fn picture(&self) -> &UiPicture {
        &self.picture
    }

    /// Another number whenever the glyphs or shades are other ones.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Takes the input that is meant for the panels on the screen.
    pub fn take_input(&mut self, input: &Input) -> Taken {
        let taken = self.pointer.take(input, &self.shown, &mut self.arranged);
        if let Some(key) = self.pointer.raised {
            self.raise(key);
        }
        taken
    }

    /// Keeps panels under the cursor or above their points in the frames between two
    /// updates.
    pub fn follow(&mut self, cursor: Option<Vec2>, view: &View, between: f32) {
        let dragged = self.pointer.dragged(cursor);
        for panel in &mut self.shown {
            let corner = match (panel.follows, dragged) {
                (Follows::World(pinned), _) => pinned.corner(view, between),
                (Follows::Cursor(track), Some((key, moved))) if key == panel.key => {
                    track.corner(moved)
                }
                (Follows::Nothing | Follows::Cursor(_), _) => continue,
            };
            let by = corner - panel.area.low;
            if by != IVec2::ZERO {
                panel.shift(by);
                self.picture.shift(&panel.part, by);
                self.revision += 1;
            }
        }
    }

    pub fn begin(&mut self) {
        self.tree.clear();
        self.ids.clear();
    }

    /// Places and draws the panels added since `begin`.
    pub fn finish(&mut self, screen: [u32; 2], camera: &Camera) {
        let room = ivec2(screen[0] as i32, screen[1] as i32);
        let grid_of = |panel: &Panel| Grid::of(panel, room);
        let panels = self.tree.panels.iter();
        let rooms: Vec<IVec2> = panels.map(|p| grid_of(&p.panel).room).collect();
        layout::lay_out(&mut self.tree, &rooms);
        layout::scroll(&mut self.tree, &mut self.arranged.scrolled);
        std::mem::swap(&mut self.picture, &mut self.last_picture);
        self.picture.clear();
        let order = self.order();
        let view = camera.view(screen);
        let before = std::mem::take(&mut self.shown);
        for number in order {
            let grid = grid_of(&self.tree.panels[number].panel);
            if let Some(spot) = self.spot(number, &grid, room, &view) {
                self.show(number, spot, &grid);
            }
        }
        self.glide_from(&before);
        if self.picture.differs_from(&self.last_picture) {
            self.revision += 1;
        }
    }

    /// The id itself, or another one if it came up before in this update.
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

    /// Lets the points under panels glide from where they were in the last update.
    fn glide_from(&mut self, before: &[ShownPanel]) {
        for panel in &mut self.shown {
            let last = before.iter().find(|last| last.key == panel.key);
            if let Follows::World(pinned) = &mut panel.follows
                && let Some(Follows::World(last)) = last.map(|last| last.follows)
            {
                pinned.last = last.point;
            }
        }
    }

    /// `None` for a panel at the cursor when there is no cursor.
    fn spot(
        &mut self,
        number: usize,
        grid: &Grid,
        screen: IVec2,
        view: &View,
    ) -> Option<Spot> {
        let TreePanel { panel, root } = &self.tree.panels[number];
        let size = self.tree.nodes[*root].area.size();
        let start = |anchor: Anchor| {
            grid.in_pixels(anchor.corner(size, grid.room) + panel.shift)
        };
        match panel.place {
            Place::Fixed(anchor) => Some(Spot::still(start(anchor))),
            Place::Draggable(anchor) => {
                let track = Track {
                    start: start(anchor),
                    first: grid.corner,
                    last: grid.in_pixels(grid.room - size),
                };
                Some(self.dragged_spot(panel.key, track, grid))
            }
            Place::Above(point) => {
                let up = ivec2(size.x * grid.cell.x / 2, size.y * grid.cell.y);
                let pinned = Pinned {
                    last: point,
                    point,
                    offset: panel.shift * grid.cell - up,
                };
                Some(Spot {
                    corner: pinned.corner(view, 1.0),
                    follows: Follows::World(pinned),
                })
            }
            Place::Cursor => {
                let cursor = self.pointer.cursor?.as_ivec2();
                let beside = cursor + (panel.shift + 1) * grid.cell;
                let last = screen - size * grid.cell;
                Some(Spot::still(beside.min(last).max(IVec2::ZERO)))
            }
        }
    }

    fn dragged_spot(&mut self, key: u64, track: Track, grid: &Grid) -> Spot {
        let moved = self.arranged.moved.entry(key).or_default();
        if !self.pointer.is_dragging(key) {
            *moved = grid.snapped(*moved);
        }
        let corner = track.corner(*moved);
        *moved = corner - track.start;
        Spot {
            corner,
            follows: Follows::Cursor(track),
        }
    }

    fn show(&mut self, number: usize, spot: Spot, grid: &Grid) {
        let (corner, cell) = (spot.corner, grid.cell);
        let start = self.picture.mark();
        let TreePanel { panel, root } = &self.tree.panels[number];
        let light = panel.backdrop.light();
        if light < 1.0 {
            let area = self.tree.nodes[*root].area.in_pixels(corner, cell);
            self.picture.add_shade(area, light);
        }
        self.show_portraits(number, corner, cell);
        self.show_characters(number, corner, cell);
        let part = start..self.picture.mark();
        let shown = self.shown_panel(number, spot, cell, part);
        self.shown.push(shown);
    }

    fn show_portraits(&mut self, number: usize, corner: IVec2, cell: IVec2) {
        let nodes = self.tree.nodes.iter().filter(|node| node.panel == number);
        let portraits = nodes.filter_map(|node| match node.kind {
            Kind::Portrait(portrait) => Some((portrait, node)),
            _ => None,
        });
        for (portrait, node) in portraits {
            let visible = node.area.overlap(&node.clip);
            if !visible.is_empty() {
                self.picture.add_portrait(PlacedPortrait {
                    portrait,
                    area: node.area.in_pixels(corner, cell),
                    visible: visible.in_pixels(corner, cell),
                });
            }
        }
    }

    fn show_characters(&mut self, number: usize, corner: IVec2, cell: IVec2) {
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
        self.picture.add_glyphs(glyphs);
    }

    fn shown_panel(
        &self,
        number: usize,
        Spot { corner, follows }: Spot,
        cell: IVec2,
        part: Range<Mark>,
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
            part,
            follows,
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
    /// The middle of the first glyph that is this character.
    pub fn find(&self, character: char) -> Option<glam::Vec2> {
        let mut glyphs = self.picture.glyphs.iter();
        let found = glyphs.find(|glyph| glyph.character == character)?;
        Some(found.position)
    }

    /// What the last painted panel looks like in a terminal.
    pub fn rows(&self) -> Vec<String> {
        self.canvas.rows()
    }
}
