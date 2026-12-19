use bevy::math::IVec2;

use super::panel::Panel;
use super::stack::{Align, Direction, Length, Stack};
use super::widgets::{Meter, Portrait};
use glyphs::picture::Ink;
use glyphs::picture::Rect;

/// The panels and widgets of one update. A widget comes after the one it is in, so
/// going forwards visits parents first and going backwards children first.
#[derive(Default)]
pub(super) struct Tree {
    pub panels: Vec<TreePanel>,
    pub nodes: Vec<Node>,
    /// The words of all texts, one after the other.
    pub words: String,
    /// The cells of all sketches.
    pub sketched: Vec<Option<(char, Ink)>>,
}

pub(super) struct TreePanel {
    pub panel: Panel,
    pub root: usize,
}

pub(super) struct Node {
    pub kind: Kind,
    pub size: [Length; 2],
    /// Set on what the player can press.
    pub press: Option<u64>,
    /// The place in `Tree::panels` of the panel it is in.
    pub panel: usize,
    pub parent: Option<usize>,
    pub first_child: Option<usize>,
    last_child: Option<usize>,
    pub next: Option<usize>,
    /// The size it needs.
    pub fit: IVec2,
    /// The cells it got, counted from the panel's corner.
    pub area: Rect,
    /// The cells it may draw on, because it is not scrolled out of view.
    pub clip: Rect,
}

pub(super) enum Kind {
    Stack(Arrangement),
    /// Rows that may be more than there is room for.
    Scroll {
        id: u64,
        arrangement: Arrangement,
    },
    Text {
        words: std::ops::Range<usize>,
        widest: Option<u16>,
        ink: Ink,
    },
    /// One character again and again.
    Filler(char, Ink),
    /// A line that runs in this direction.
    Rule(Direction),
    Meter(Meter),
    Portrait(Portrait),
    Sketch {
        first_cell: usize,
        size: IVec2,
    },
}

/// How a node places its children.
#[derive(Clone, Copy)]
pub(super) struct Arrangement {
    pub direction: Direction,
    pub gap: i32,
    pub align: Align,
    pub padding: IVec2,
}

impl From<Stack> for Arrangement {
    fn from(stack: Stack) -> Self {
        Self {
            direction: stack.direction,
            gap: stack.gap.into(),
            align: stack.align,
            padding: IVec2::ZERO,
        }
    }
}

impl Node {
    pub fn arrangement(&self) -> Option<Arrangement> {
        match self.kind {
            Kind::Stack(arrangement) | Kind::Scroll { arrangement, .. } => {
                Some(arrangement)
            }
            _ => None,
        }
    }
}

impl Tree {
    pub fn clear(&mut self) {
        self.panels.clear();
        self.nodes.clear();
        self.words.clear();
        self.sketched.clear();
    }

    /// Starts a panel and returns its root, which its widgets go into.
    pub fn add_panel(&mut self, panel: Panel) -> usize {
        let stack = Stack::column().gap(panel.gap);
        let arrangement = Arrangement {
            padding: panel.padding(),
            ..stack.into()
        };
        let root = self.nodes.len();
        let (size, number) = (panel.size, self.panels.len());
        self.nodes
            .push(Node::new(Kind::Stack(arrangement), size, number));
        self.panels.push(TreePanel { panel, root });
        root
    }

    pub fn add(&mut self, parent: usize, kind: Kind, size: [Length; 2]) -> usize {
        let index = self.nodes.len();
        let node = Node {
            parent: Some(parent),
            ..Node::new(kind, size, self.nodes[parent].panel)
        };
        self.nodes.push(node);
        match self.nodes[parent].last_child.replace(index) {
            Some(sibling) => self.nodes[sibling].next = Some(index),
            None => self.nodes[parent].first_child = Some(index),
        }
        index
    }

    pub fn children(&self, parent: usize) -> impl Iterator<Item = usize> {
        let first = self.nodes[parent].first_child;
        std::iter::successors(first, |&child| self.nodes[child].next)
    }
}

impl Node {
    fn new(kind: Kind, size: [Length; 2], panel: usize) -> Self {
        Self {
            kind,
            size,
            press: None,
            panel,
            parent: None,
            first_child: None,
            last_child: None,
            next: None,
            fit: IVec2::ZERO,
            area: Rect::default(),
            clip: Rect::default(),
        }
    }
}
