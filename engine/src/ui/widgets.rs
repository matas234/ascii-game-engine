use glam::{IVec2, UVec2, Vec3, uvec2, vec3};

use super::stack::Length;
use super::theme::Ink;
use crate::scene::ObjectId;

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

/// An object of the world seen on its own, drawn in glyphs like the world. It shows
/// the object as it is now, its animation included, wherever it stands. Objects that
/// are not `visible` in the world can have portraits too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Portrait {
    pub(crate) object: ObjectId,
    /// Radians anticlockwise, seen from above. At 0 the object faces the player.
    pub(crate) turn: f32,
    /// Radians that the player looks down.
    pub(crate) pitch: f32,
    pub(crate) zoom: f32,
    pub(super) size: [Length; 2],
}

impl Portrait {
    pub fn of(object: ObjectId) -> Self {
        Self {
            object,
            turn: 0.0,
            pitch: 0.2,
            zoom: 1.0,
            size: [Length::FILL; 2],
        }
    }

    pub fn turned(self, turn: f32) -> Self {
        Self { turn, ..self }
    }

    /// Looks down by some radians.
    pub fn from_above(self, pitch: f32) -> Self {
        Self { pitch, ..self }
    }

    /// Times the size at which the whole model fits.
    pub fn zoomed(self, zoom: f32) -> Self {
        Self { zoom, ..self }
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
