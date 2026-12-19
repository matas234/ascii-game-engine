use std::ops::Range;

use glam::{IVec2, Vec2};

use super::rect::Rect;
use super::theme::Ink;
use super::widgets::Portrait;
use crate::glyph::CellSize;

/// What the renderer draws over the world.
#[derive(Debug, Default)]
pub(crate) struct UiPicture {
    pub glyphs: Vec<UiGlyph>,
    pub shades: Vec<Shade>,
    pub portraits: Vec<PlacedPortrait>,
    /// What to draw in which order.
    pub steps: Vec<Step>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct UiGlyph {
    pub character: char,
    pub size: CellSize,
    /// The middle of the cell, in pixels from the screen's top left corner.
    pub position: Vec2,
    pub ink: Ink,
}

/// A rectangle of the screen where less of what lies below comes through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shade {
    pub area: Rect,
    /// The share of light that is left.
    pub light: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PlacedPortrait {
    pub portrait: Portrait,
    /// In pixels of the screen.
    pub area: Rect,
    /// The part of it that is not scrolled out of view.
    pub visible: Rect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Shades(Range<u32>),
    Glyphs(Range<u32>),
    Portrait(usize),
}

/// A moment while a picture is made. What lies between two of them is one panel.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mark {
    glyphs: usize,
    shades: usize,
    portraits: usize,
}

impl UiPicture {
    pub fn clear(&mut self) {
        self.glyphs.clear();
        self.shades.clear();
        self.portraits.clear();
        self.steps.clear();
    }

    /// Whether the graphics card needs other glyphs and shades than for `other`.
    pub fn differs_from(&self, other: &Self) -> bool {
        self.glyphs != other.glyphs || self.shades != other.shades
    }

    pub fn mark(&self) -> Mark {
        Mark {
            glyphs: self.glyphs.len(),
            shades: self.shades.len(),
            portraits: self.portraits.len(),
        }
    }

    /// Moves what was added between two marks.
    pub fn shift(&mut self, Range { start, end }: &Range<Mark>, by: IVec2) {
        for glyph in &mut self.glyphs[start.glyphs..end.glyphs] {
            glyph.position += by.as_vec2();
        }
        for shade in &mut self.shades[start.shades..end.shades] {
            shade.area = shade.area.shifted(by);
        }
        for placed in &mut self.portraits[start.portraits..end.portraits] {
            placed.area = placed.area.shifted(by);
            placed.visible = placed.visible.shifted(by);
        }
    }

    pub fn add_shade(&mut self, area: Rect, light: f32) {
        self.shades.push(Shade { area, light });
        let end = self.shades.len() as u32;
        match self.steps.last_mut() {
            Some(Step::Shades(range)) => range.end = end,
            _ => self.steps.push(Step::Shades(end - 1..end)),
        }
    }

    /// A portrait on black, whatever is behind it.
    pub fn add_portrait(&mut self, placed: PlacedPortrait) {
        self.add_shade(placed.visible, 0.0);
        self.steps.push(Step::Portrait(self.portraits.len()));
        self.portraits.push(placed);
    }

    pub fn add_glyphs(&mut self, glyphs: impl Iterator<Item = UiGlyph>) {
        let start = self.glyphs.len() as u32;
        self.glyphs.extend(glyphs);
        let end = self.glyphs.len() as u32;
        if start == end {
            return;
        }
        match self.steps.last_mut() {
            Some(Step::Glyphs(range)) => range.end = end,
            _ => self.steps.push(Step::Glyphs(start..end)),
        }
    }
}
