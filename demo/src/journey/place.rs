use bevy::prelude::*;
use glyphs::prelude::*;

use super::builder::{DOORSTEP, LevelBuilder, LevelError};
use super::{courtyard, dungeon};

/// Somewhere the hero can be. Each has a level of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    Courtyard,
    Dungeon,
}

impl Place {
    pub fn file(self) -> &'static str {
        match self {
            Self::Courtyard => "levels/courtyard.blend",
            Self::Dungeon => "levels/dungeon.blend",
        }
    }

    /// Adds everything that is not in the file.
    pub fn furnish(
        self,
        builder: &mut LevelBuilder,
        level: Entity,
    ) -> Result<(), LevelError> {
        match self {
            Self::Courtyard => courtyard::furnish(builder, level),
            Self::Dungeon => dungeon::furnish(builder, level),
        }
    }

    /// The marker where a game begins that begins here.
    pub fn main_entrance(self) -> &'static str {
        match self {
            Self::Courtyard => "Player start",
            Self::Dungeon => DOORSTEP,
        }
    }

    /// Where its door leads.
    pub fn beyond(self) -> Self {
        match self {
            Self::Courtyard => Self::Dungeon,
            Self::Dungeon => Self::Courtyard,
        }
    }

    pub fn sky(self) -> Sky {
        match self {
            Self::Courtyard => courtyard::moonlight(),
            Self::Dungeon => dungeon::gloom(),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Courtyard => "The courtyard",
            Self::Dungeon => "The dungeon",
        }
    }
}
