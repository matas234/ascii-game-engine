use std::ops::{Deref, DerefMut};

use slotmap::{Key, SlotMap};

/// A slot map that knows when it changed.
pub(crate) struct Registry<K: Key, V> {
    entries: SlotMap<K, V>,
    changes: u64,
}

impl<K: Key, V> Default for Registry<K, V> {
    fn default() -> Self {
        Self {
            entries: SlotMap::with_key(),
            changes: 0,
        }
    }
}

impl<K: Key, V> Registry<K, V> {
    pub fn insert(&mut self, value: V) -> K {
        self.changes += 1;
        self.entries.insert(value)
    }

    pub fn remove(&mut self, key: K) -> Option<V> {
        self.changes += 1;
        self.entries.remove(key)
    }

    /// Grows whenever something comes or goes.
    pub fn changes(&self) -> u64 {
        self.changes
    }
}

impl<K: Key, V> Deref for Registry<K, V> {
    type Target = SlotMap<K, V>;

    fn deref(&self) -> &Self::Target {
        &self.entries
    }
}

impl<K: Key, V> DerefMut for Registry<K, V> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.entries
    }
}
