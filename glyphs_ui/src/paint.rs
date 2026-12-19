//! Draws laid out widgets onto the cells of their panel.

use bevy::math::{IVec2, ivec2};

use super::canvas::{Canvas, Lines, Rule};
use super::panel::Frame;
use super::text::{cells_in, rows};
use super::theme::Theme;
use super::tree::{Kind, Node, Tree};
use super::widgets::Meter;
use glyphs::picture::Ink;
use glyphs::picture::Rect;

const CLOSE: &str = "[x]";

pub(super) struct Painter<'a> {
    pub tree: &'a Tree,
    pub theme: &'a Theme,
    pub canvas: &'a mut Canvas,
}

/// Where the close button is in a panel this wide.
pub(super) fn close_area(width: i32) -> Rect {
    let length = cells_in(CLOSE);
    Rect::at(ivec2(width - length - 2, 0), ivec2(length, 1))
}

impl Painter<'_> {
    /// Draws a panel. `is_closing` tells whether its close button is under the cursor.
    pub fn paint(&mut self, number: usize, is_closing: bool) {
        let panel = &self.tree.panels[number];
        let size = self.tree.nodes[panel.root].area.size();
        let lines = Lines::from(panel.panel.frame);
        let ink = panel.panel.frame_ink.unwrap_or(self.theme.frame);
        self.canvas.reset(size);
        if panel.panel.frame != Frame::None {
            self.canvas.frame(&lines, ink);
            self.paint_title(number, size.x, is_closing);
        }
        let nodes = || self.tree.nodes.iter().filter(|node| node.panel == number);
        let rules: Vec<Rule> = nodes()
            .filter(|node| is_seen(node))
            .filter_map(|node| match node.kind {
                Kind::Rule(direction) => Some(Rule {
                    area: node.area,
                    direction,
                }),
                _ => None,
            })
            .collect();
        nodes().for_each(|node| self.paint_node(node));
        let canvas = &mut self.canvas;
        rules.iter().for_each(|rule| canvas.rule(rule, &lines, ink));
        let canvas = &mut self.canvas;
        rules
            .iter()
            .for_each(|rule| canvas.join_ends(rule, &lines, ink));
    }

    fn paint_title(&mut self, number: usize, width: i32, is_closing: bool) {
        let panel = &self.tree.panels[number].panel;
        let close = close_area(width);
        let mut clip = Rect::at(ivec2(1, 0), ivec2(width - 2, 1));
        if panel.is_closable {
            let ink = match is_closing {
                true => self.theme.hot,
                false => self.theme.button,
            };
            self.canvas.write(close.low, CLOSE, ink, &clip);
            clip.high.x = close.low.x;
        }
        if let Some(title) = &panel.title {
            let title = format!(" {title} ");
            let ink = self.theme.title;
            self.canvas.write(ivec2(2, 0), &title, ink, &clip);
        }
    }

    fn paint_node(&mut self, node: &Node) {
        if !is_seen(node) {
            return;
        }
        let low = node.area.low;
        let clip = node.area.overlap(&node.clip);
        match &node.kind {
            Kind::Stack(_) | Kind::Rule(_) | Kind::Portrait(_) => {}
            Kind::Scroll { .. } => self.paint_bar(node),
            Kind::Text { words, widest, ink } => {
                let width = widest.map(|_| node.area.size().x as usize);
                let rows = rows(&self.tree.words[words.clone()], width);
                for (down, row) in (0..).zip(rows) {
                    self.canvas.write(low + ivec2(0, down), row, *ink, &clip);
                }
            }
            Kind::Filler(character, ink) => {
                let row = |y| (clip.low.x..clip.high.x).map(move |x| ivec2(x, y));
                for at in (clip.low.y..clip.high.y).flat_map(row) {
                    self.canvas.put(at, *character, *ink, &clip);
                }
            }
            Kind::Meter(meter) => self.paint_meter(node, meter, &clip),
            Kind::Sketch { first_cell, size } => {
                self.paint_sketch(*first_cell, *size, low, &clip);
            }
        }
    }

    fn paint_meter(&mut self, node: &Node, meter: &Meter, clip: &Rect) {
        let width = node.area.size().x;
        let filled = meter.share.clamp(0.0, 1.0) * width as f32;
        for column in 0..width {
            let (character, ink) = match meter_character(filled - column as f32) {
                Some(character) => (character, Ink::new(meter.colour)),
                None => ('.', self.theme.faint),
            };
            let at = node.area.low + ivec2(column, 0);
            self.canvas.put(at, character, ink, clip);
        }
    }

    fn paint_sketch(&mut self, first: usize, size: IVec2, low: IVec2, clip: &Rect) {
        let places = (0..size.y).flat_map(|y| (0..size.x).map(move |x| ivec2(x, y)));
        for (at, cell) in places.zip(&self.tree.sketched[first..]) {
            if let Some((character, ink)) = cell {
                self.canvas.put(low + at, *character, *ink, clip);
            }
        }
    }

    /// Shows which part of the rows is in view, if it is not all of them.
    fn paint_bar(&mut self, node: &Node) {
        let Some(content) = self.tree.scrolled_area(node) else {
            return;
        };
        let view = node.area.size().y;
        let (whole, above) = (content.size().y, node.area.low.y - content.low.y);
        if whole <= view {
            return;
        }
        let thumb = (view * view / whole).max(1);
        let hidden = whole - view;
        let top = (above * (view - thumb) + hidden / 2) / hidden;
        let corner = ivec2(node.area.high.x - 1, node.area.low.y);
        for down in 0..view {
            let character = match (top..top + thumb).contains(&down) {
                true => '█',
                false => '░',
            };
            let at = corner + ivec2(0, down);
            self.canvas.put(at, character, self.theme.frame, &node.clip);
        }
    }
}

fn is_seen(node: &Node) -> bool {
    !node.area.overlap(&node.clip).is_empty()
}

/// How full one cell of a meter is, as a character that gets denser. `None` for an empty
/// cell.
fn meter_character(filled: f32) -> Option<char> {
    const RAMP: [char; 5] = ['-', '=', '+', '*', '#'];
    let step = (filled.min(1.0) * RAMP.len() as f32).round() as usize;
    RAMP.get(step.checked_sub(1)?).copied()
}
