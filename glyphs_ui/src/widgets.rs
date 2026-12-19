use bevy::math::{IVec2, UVec2, Vec3, uvec2, vec3};
use bevy::prelude::Entity;

use super::stack::Length;
use glyphs::picture::{Ink, Subject};

/// A bar that shows a share of something, such as health: `#######*....`
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meter {
    pub(super) share: f32,
    pub(super) colour: Vec3,
    pub(super) width: Length,
}

impl Meter {
    /// From 0 for empty to 1 for full.
    pub fn new(share: f32) -> Self {
        Self {
            share,
            colour: vec3(0.75, 0.62, 0.4),
            width: Length::FILL,
        }
    }

    pub fn coloured(self, colour: Vec3) -> Self {
        Self { colour, ..self }
    }

    pub fn wide(self, width: impl Into<Length>) -> Self {
        Self {
            width: width.into(),
            ..self
        }
    }
}

/// A thing of the world seen on its own, drawn in glyphs like the world. It shows the
/// thing as it is now, its animation included, wherever it stands. Things that are
/// hidden in the world can have portraits too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Portrait {
    pub(super) subject: Subject,
    pub(super) size: [Length; 2],
}

impl Portrait {
    /// `thing` is what has the `GridRole`.
    pub fn of(thing: Entity) -> Self {
        Self {
            subject: Subject {
                thing,
                turn: 0.0,
                pitch: 0.2,
                zoom: 1.0,
            },
            size: [Length::FILL; 2],
        }
    }

    /// Radians anticlockwise, seen from above. At 0 the thing faces the player.
    pub fn turned(mut self, turn: f32) -> Self {
        self.subject.turn = turn;
        self
    }

    /// Looks down by some radians.
    pub fn from_above(mut self, pitch: f32) -> Self {
        self.subject.pitch = pitch;
        self
    }

    /// Times the size at which the whole thing fits.
    pub fn zoomed(mut self, zoom: f32) -> Self {
        self.subject.zoom = zoom;
        self
    }

    pub fn wide(mut self, width: impl Into<Length>) -> Self {
        self.size[0] = width.into();
        self
    }

    pub fn high(mut self, height: impl Into<Length>) -> Self {
        self.size[1] = height.into();
        self
    }
}

/// Characters set one by one, for what no widget draws: a map, a graph, an icon.
#[derive(Clone, Debug, PartialEq)]
pub struct Sketch {
    size: UVec2,
    pub(super) cells: Vec<Option<(char, Ink)>>,
}

impl Sketch {
    pub fn new(width: u16, height: u16) -> Self {
        let size = uvec2(width.into(), height.into());
        Self {
            size,
            cells: vec![None; size.element_product() as usize],
        }
    }

    /// Writes a character at a column and a row. Outside the sketch nothing happens.
    pub fn put(&mut self, at: UVec2, character: char, ink: Ink) {
        if at.cmplt(self.size).all() {
            let index = at.y * self.size.x + at.x;
            self.cells[index as usize] = Some((character, ink));
        }
    }

    pub fn size(&self) -> UVec2 {
        self.size
    }

    pub(super) fn extent(&self) -> IVec2 {
        self.size.as_ivec2()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sketch_ignores_what_is_outside() {
        let ink = Ink::new(Vec3::ONE);
        let mut sketch = Sketch::new(3, 2);
        sketch.put(uvec2(2, 1), '#', ink);
        sketch.put(uvec2(3, 0), '#', ink);
        let drawn = sketch.cells.iter().filter(|cell| cell.is_some()).count();
        assert_eq!((drawn, sketch.cells[5]), (1, Some(('#', ink))));
    }
}
