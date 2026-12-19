use engine::prelude::*;
use engine::scene::Sky;

use crate::courtyard::{Animals, Courtyard, moonlight};
use crate::dungeon;
use crate::error::DemoError;
use crate::grounds::{self, Bending};
use crate::hero::Hero;
use crate::pond::Pond;
use crate::props::Props;

/// The zone of the door to the other place. Going in there leads through it.
pub const DOOR: &str = "Door";
/// Where those stand who come through the door.
pub const DOORSTEP: &str = "Doorstep";

/// Somewhere the hero can be. Each has a level of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    Courtyard,
    Dungeon,
}

impl Place {
    /// Reads and fills its level. Takes a while.
    pub fn level(self, bending: Bending) -> Result<Level, DemoError> {
        match self {
            Self::Courtyard => grounds::fill(bending),
            Self::Dungeon => dungeon::fill(),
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
            Self::Courtyard => moonlight(),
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

/// The place that is in the world now.
pub struct Here {
    level: LevelId,
    door: ZoneId,
    /// Where the hero came in.
    entrance: Vec3,
    props: Props,
    dwellers: Dwellers,
}

enum Dwellers {
    Courtyard(Box<Courtyard>),
    Dungeon,
}

impl Here {
    /// Adds a place to the world, entered at a marker. Adds nothing if that fails.
    pub fn settle(
        world: &mut World,
        (place, level): (Place, &Level),
        entrance: &'static str,
        animals: &Animals,
    ) -> Result<Self, DemoError> {
        let id = world.add_level(level, Vec3::ZERO)?;
        let settled = Self::of(world, place, id, entrance, animals);
        settled.inspect_err(|_| world.remove_level(id))
    }

    fn of(
        world: &mut World,
        place: Place,
        level: LevelId,
        entrance: &'static str,
        animals: &Animals,
    ) -> Result<Self, DemoError> {
        let dwellers = match place {
            Place::Courtyard => {
                let courtyard = Courtyard::settle(world, level, animals)?;
                Dwellers::Courtyard(Box::new(courtyard))
            }
            Place::Dungeon => Dwellers::Dungeon,
        };
        let here = world.level(level).ok_or(DemoError::Gone)?;
        let marker = here.marker(entrance);
        let marker = marker.ok_or(DemoError::MissingMarker(entrance))?;
        Ok(Self {
            level,
            door: here.zone(DOOR).ok_or(DemoError::MissingZone(DOOR))?,
            entrance: marker.transform.position,
            props: Props::of(here),
            dwellers,
        })
    }

    pub fn place(&self) -> Place {
        match self.dwellers {
            Dwellers::Courtyard(_) => Place::Courtyard,
            Dwellers::Dungeon => Place::Dungeon,
        }
    }

    pub fn entrance(&self) -> Vec3 {
        self.entrance
    }

    pub fn recall(&self, world: &mut World, memory: &LevelMemory) {
        world.recall(self.level, memory);
    }

    /// Removes the place and gives what to recall when it comes back.
    pub fn leave(self, world: &mut World) -> LevelMemory {
        let memory = world.level(self.level).map(|level| level.memory());
        world.remove_level(self.level);
        memory.unwrap_or_default()
    }

    pub fn update(
        &mut self,
        world: &mut World,
        hero: &mut Hero,
        pond: &Pond,
        tick: &Tick,
    ) {
        self.props.update(world, pond, tick);
        match &mut self.dwellers {
            Dwellers::Courtyard(courtyard) => courtyard.update(world, hero),
            Dwellers::Dungeon => {}
        }
    }

    /// Whether the hero went into the door just now.
    pub fn is_left_by(&self, world: &World, hero: ObjectId) -> bool {
        let gone_in = Crossing {
            zone: self.door,
            object: hero,
            way: Way::In,
        };
        world.crossings().contains(&gone_in)
    }

    pub fn greet(&self, now: f32, ui: &mut Ui) {
        match &self.dwellers {
            Dwellers::Courtyard(courtyard) => courtyard.greet(now, ui),
            Dwellers::Dungeon => {}
        }
    }

    #[cfg(test)]
    pub fn props(&self) -> &Props {
        &self.props
    }

    #[cfg(test)]
    pub fn is_in_the_chapel(&self, world: &World, hero: ObjectId) -> bool {
        match &self.dwellers {
            Dwellers::Courtyard(courtyard) => courtyard.is_in_the_chapel(world, hero),
            Dwellers::Dungeon => false,
        }
    }
}
