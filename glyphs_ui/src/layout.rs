//! Turns what widgets need into the cells they get. Widths come first, because how
//! many rows a text takes depends on its width.

use std::collections::HashMap;

use bevy::math::IVec2;

use glyphs::picture::Rect;

use super::stack::{Align, Length};
use super::text::{cells_in, rows};
use super::tree::{Arrangement, Kind, Node, Tree};

const WIDTH: usize = 0;
const HEIGHT: usize = 1;
const SMALLEST_METER: i32 = 4;

/// Places every widget within its panel. `rooms` has the largest size of each panel.
pub(super) fn lay_out(tree: &mut Tree, rooms: &[IVec2]) {
    for axis in [WIDTH, HEIGHT] {
        measure(tree, axis);
        place(tree, axis, rooms);
    }
}

fn measure(tree: &mut Tree, axis: usize) {
    for index in (0..tree.nodes.len()).rev() {
        let fit = match tree.nodes[index].size[axis] {
            Length::Cells(cells) => cells.into(),
            Length::Fit | Length::Share(_) => needed(tree, index, axis),
        };
        tree.nodes[index].fit[axis] = fit;
    }
}

fn needed(tree: &Tree, index: usize, axis: usize) -> i32 {
    let node = &tree.nodes[index];
    match &node.kind {
        Kind::Stack(arrangement) => contents(tree, index, arrangement, axis),
        Kind::Scroll { arrangement, .. } => match axis {
            // One more column for the bar.
            WIDTH => contents(tree, index, arrangement, WIDTH) + 1,
            _ => 1,
        },
        Kind::Text { words, widest, .. } => {
            let text = &tree.words[words.clone()];
            let widest = widest.map(usize::from);
            if axis == WIDTH {
                return rows(text, widest).map(cells_in).max().unwrap_or(0);
            }
            let width = widest.map(|_| node.area.size().x.max(1) as usize);
            rows(text, width).count().max(1) as i32
        }
        Kind::Filler(..) => axis as i32,
        Kind::Rule(_) | Kind::Portrait(_) => 1,
        Kind::Meter(_) if axis == WIDTH => SMALLEST_METER,
        Kind::Meter(_) => 1,
        Kind::Sketch { size, .. } => size[axis],
    }
}

/// The size of a node's children together, with gaps and padding.
fn contents(tree: &Tree, index: usize, how: &Arrangement, axis: usize) -> i32 {
    let sizes = tree
        .children(index)
        .map(|child| tree.nodes[child].fit[axis]);
    let inside = if how.direction.axis() == axis {
        sizes.reduce(|total, size| total + how.gap + size)
    } else {
        sizes.max()
    };
    inside.unwrap_or(0) + 2 * how.padding[axis]
}

fn place(tree: &mut Tree, axis: usize, rooms: &[IVec2]) {
    for (panel, room) in tree.panels.iter().zip(rooms) {
        let root = &mut tree.nodes[panel.root];
        let wanted = match root.size[axis] {
            Length::Share(_) => room[axis],
            Length::Fit | Length::Cells(_) => root.fit[axis],
        };
        root.area.low[axis] = 0;
        root.area.high[axis] = wanted.min(room[axis]);
    }
    for index in 0..tree.nodes.len() {
        let Some(how) = tree.nodes[index].arrangement() else {
            continue;
        };
        match how.direction.axis() == axis {
            true => place_along(tree, index, &how, axis),
            false => place_across(tree, index, &how, axis),
        }
    }
}

/// The room inside a node's padding: where it starts and how long it is.
fn inside(node: &Node, how: &Arrangement, axis: usize) -> (i32, i32) {
    let start = node.area.low[axis] + how.padding[axis];
    let bar = match node.kind {
        Kind::Scroll { .. } if axis == WIDTH => 1,
        _ => 0,
    };
    let room = node.area.size()[axis] - 2 * how.padding[axis] - bar;
    (start, room.max(0))
}

fn place_along(tree: &mut Tree, index: usize, how: &Arrangement, axis: usize) {
    let children: Vec<usize> = tree.children(index).collect();
    let gaps = how.gap * (children.len() as i32 - 1).max(0);
    let (start, mut room) = inside(&tree.nodes[index], how, axis);
    let nodes = &tree.nodes;
    if let Kind::Scroll { .. } = nodes[index].kind {
        let whole = children.iter().map(|&child| nodes[child].fit[axis]).sum();
        room = room.max(i32::saturating_add(whole, gaps));
    }
    let wants: Vec<Want> = children
        .iter()
        .map(|&child| Want::of(&nodes[child], axis))
        .collect();
    let mut from = start;
    for (&child, size) in children.iter().zip(split(room - gaps, &wants)) {
        // What has no room left is cut short, so wrapped text knows where to wrap.
        let end = (from + size).min(start + room).max(from);
        let area = &mut tree.nodes[child].area;
        (area.low[axis], area.high[axis]) = (from, end);
        from = end + how.gap;
    }
}

fn place_across(tree: &mut Tree, index: usize, how: &Arrangement, axis: usize) {
    let (start, room) = inside(&tree.nodes[index], how, axis);
    let children: Vec<usize> = tree.children(index).collect();
    for child in children {
        let node = &mut tree.nodes[child];
        let fit = node.fit[axis].min(room);
        let size = match (node.size[axis], how.align) {
            (Length::Share(_), _) | (Length::Fit, Align::Stretch) => room,
            _ => fit,
        };
        let before = match how.align {
            Align::Stretch | Align::Start => 0,
            Align::Middle => (room - size) / 2,
            Align::End => room - size,
        };
        node.area.low[axis] = start + before;
        node.area.high[axis] = start + before + size;
    }
}

/// How much of a row or column a widget asks for.
#[derive(Clone, Copy, Debug)]
enum Want {
    Exactly(i32),
    Share { weight: i32, least: i32 },
}

impl Want {
    fn of(node: &Node, axis: usize) -> Self {
        let least = node.fit[axis];
        match node.size[axis] {
            Length::Share(weight) if weight > 0 => Self::Share {
                weight: weight.into(),
                least,
            },
            _ => Self::Exactly(least),
        }
    }
}

/// Splits room by weight. A widget that would get less than it needs takes that much,
/// and the others split what is left.
fn split(room: i32, wants: &[Want]) -> Vec<i32> {
    let mut wants = wants.to_vec();
    loop {
        let (left, weights) = shared(room, &wants);
        let starved = wants.iter().position(|want| match *want {
            Want::Exactly(_) => false,
            Want::Share { weight, least } => left * weight < least * weights,
        });
        let Some(starved) = starved else {
            return share_out(left, weights, &wants);
        };
        if let Want::Share { least, .. } = wants[starved] {
            wants[starved] = Want::Exactly(least);
        }
    }
}

/// The room left for shares, and the sum of their weights.
fn shared(room: i32, wants: &[Want]) -> (i32, i32) {
    let start = (room, 0);
    wants
        .iter()
        .fold(start, |(left, weights), want| match *want {
            Want::Exactly(cells) => (left - cells, weights),
            Want::Share { weight, .. } => (left, weights + weight),
        })
}

fn share_out(left: i32, weights: i32, wants: &[Want]) -> Vec<i32> {
    // Rounds where shares end and not how long they are, so they add up to the room.
    let mut before = 0;
    let mut size = |want: &Want| match *want {
        Want::Exactly(cells) => cells,
        Want::Share { weight, .. } => {
            let start = left * before / weights;
            before += weight;
            left * before / weights - start
        }
    };
    wants.iter().map(&mut size).collect()
}

/// Moves the rows of scrolled widgets and works out what may be seen of everything.
/// `scrolled` has the rows that are above the view, and is kept within the contents.
pub(super) fn scroll(tree: &mut Tree, scrolled: &mut HashMap<u64, i32>) {
    let mut lifts = vec![0; tree.nodes.len()];
    for index in 0..tree.nodes.len() {
        let parent = tree.nodes[index].parent;
        let (lift, clip) = match parent {
            Some(parent) => (lifts[parent], inner_clip(&tree.nodes[parent])),
            None => (0, tree.nodes[index].area),
        };
        let node = &mut tree.nodes[index];
        node.area.low.y -= lift;
        node.area.high.y -= lift;
        node.clip = clip;
        lifts[index] = lift + own_lift(tree, index, lift, scrolled);
    }
}

fn own_lift(
    tree: &Tree,
    index: usize,
    lift: i32,
    scrolled: &mut HashMap<u64, i32>,
) -> i32 {
    let node = &tree.nodes[index];
    let (Kind::Scroll { id, .. }, Some(content)) =
        (&node.kind, tree.scrolled_area(node))
    else {
        return 0;
    };
    // The contents have not been moved yet, so they are still too low by `lift`.
    let hidden = content.high.y - lift - node.area.high.y;
    let rows = scrolled.entry(*id).or_default();
    *rows = (*rows).clamp(0, hidden.max(0));
    *rows
}

/// What the children of a node may draw on.
fn inner_clip(parent: &Node) -> Rect {
    let mut clip = parent.clip.overlap(&parent.area);
    if let Kind::Scroll { .. } = parent.kind {
        clip.high.x = clip.high.x.min(parent.area.high.x - 1);
    }
    clip
}

impl Tree {
    /// The cells that the contents of a scrolled node would take up.
    pub fn scrolled_area(&self, node: &Node) -> Option<Rect> {
        let children =
            std::iter::successors(node.first_child, |&child| self.nodes[child].next);
        children
            .map(|child| self.nodes[child].area)
            .reduce(|all, area| Rect {
                low: all.low.min(area.low),
                high: all.high.max(area.high),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn share(weight: i32, least: i32) -> Want {
        Want::Share { weight, least }
    }

    #[test]
    fn shares_fill_the_room_exactly() {
        let wants = [Want::Exactly(3), share(1, 0), share(1, 0), share(1, 0)];
        assert_eq!(split(13, &wants), [3, 3, 3, 4]);
        assert_eq!(split(12, &[share(2, 0), share(1, 0)]), [8, 4]);
    }

    #[test]
    fn a_share_is_never_shorter_than_its_contents() {
        let wants = [share(1, 7), share(1, 0), share(1, 1)];
        assert_eq!(split(11, &wants), [7, 2, 2]);
    }

    #[test]
    fn too_little_room_leaves_everyone_their_least() {
        assert_eq!(split(2, &[Want::Exactly(5), share(1, 2)]), [5, 2]);
    }
}
