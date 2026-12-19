use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{LevelId, LevelView, Piece, PieceId};
use crate::scene::{ObjectId, Transform, World};

/// What changed in a level since it was made: where its own objects are, and which are
/// gone. Save it with serde, and give it back with `World::recall`.
///
/// It knows objects by their names in the level. It leaves out speeds, animations and
/// what `World::add_to_level` added.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LevelMemory(BTreeMap<String, Fate>);

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Fate {
    /// To here, counted from the level's centre.
    Moved(Transform),
    Gone,
}

impl LevelView<'_> {
    /// What to give to `World::recall` when the level comes back.
    pub fn memory(&self) -> LevelMemory {
        let pieces = self.contents().pieces.iter();
        let fates = pieces.filter_map(|(id, piece)| {
            let fate = self.fate_of(id, piece)?;
            Some((piece.name.clone(), fate))
        });
        LevelMemory(fates.collect())
    }

    /// `None` if it is where the level had it.
    fn fate_of(&self, id: PieceId, piece: &Piece) -> Option<Fate> {
        let object = self.living(id).and_then(|id| self.world.object(id));
        let Some(object) = object else {
            return Some(Fate::Gone);
        };
        let at = self.placed.at;
        // Compares places in the world, because moving back from there rounds.
        let has_moved = object.transform != piece.object.transform.moved(at);
        has_moved.then(|| Fate::Moved(object.transform.moved(-at)))
    }
}

impl World {
    /// Puts a level's objects where they were when the memory was made, and removes
    /// those that were gone. Leaves out names that the level no longer has.
    pub fn recall(&mut self, id: LevelId, memory: &LevelMemory) {
        let Some(level) = self.level(id) else {
            return;
        };
        let at = level.placed.at;
        let fates = memory.0.iter();
        let fates: Vec<(ObjectId, Fate)> = fates
            .filter_map(|(name, &fate)| Some((level.object(name)?, fate)))
            .collect();
        for (object, fate) in fates {
            match fate {
                Fate::Moved(to) => self.put(object, to.moved(at)),
                Fate::Gone => self.despawn(object),
            }
        }
    }

    /// Moves an object and its body at once, so that rays find it there too.
    fn put(&mut self, id: ObjectId, to: Transform) {
        if let Some(object) = self.objects.get_mut(id) {
            object.teleport(to);
            self.physics.put(id, &to);
        }
    }
}
