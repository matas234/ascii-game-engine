//! Characters that lie flat over the world. The panels fill it in.

mod rect;

use std::ops::Range;

use bevy::prelude::Resource;
use glam::{Vec2, Vec3};

pub use rect::Rect;

use crate::glyph::CellSize;

/// What the renderer draws over the world.
#[derive(Clone, Debug, Default, Resource)]
pub struct UiPicture {
    pub glyphs: Vec<UiGlyph>,
    pub shades: Vec<Shade>,
    /// Count it up when the glyphs or shades change, so that they are uploaded again.
    pub revision: u64,
    /// What to draw in which order.
    pub steps: Vec<Step>,
}

/// What a character is drawn with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    /// Linear RGB.
    pub colour: Vec3,
    /// 0 for none. Around 1 for a lamp.
    pub glow: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiGlyph {
    pub character: char,
    pub size: CellSize,
    /// The middle of the cell, in pixels from the screen's top left corner.
    pub position: Vec2,
    pub ink: Ink,
}

/// A rectangle of the screen where less of what lies below comes through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shade {
    pub area: Rect,
    /// The share of light that is left.
    pub light: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Shades(Range<u32>),
    Glyphs(Range<u32>),
}

impl UiPicture {
    pub fn clear(&mut self) {
        self.glyphs.clear();
        self.shades.clear();
        self.steps.clear();
    }

    pub fn add_shade(&mut self, area: Rect, light: f32) {
        self.shades.push(Shade { area, light });
        let end = self.shades.len() as u32;
        match self.steps.last_mut() {
            Some(Step::Shades(range)) => range.end = end,
            _ => self.steps.push(Step::Shades(end - 1..end)),
        }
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
