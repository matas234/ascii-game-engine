use std::ops::{Deref, DerefMut};

use slotmap::{Key, SlotMap};

/// A slot map that can list what was added to it for a while, so that a level knows what
/// belongs to it.
pub(crate) struct Registry<K: Key, V> {
    entries: SlotMap<K, V>,
    /// The lists being made. New keys go into the last one.
    lists: Vec<Vec<K>>,
    changes: u64,
}

impl<K: Key, V> Default for Registry<K, V> {
    fn default() -> Self {
        Self {
            entries: SlotMap::with_key(),
            lists: Vec::new(),
            changes: 0,
        }
    }
}

impl<K: Key, V> Registry<K, V> {
    pub fn insert(&mut self, value: V) -> K {
        self.changes += 1;
        let key = self.entries.insert(value);
        if let Some(list) = self.lists.last_mut() {
            list.push(key);
        }
        key
    }

    pub fn remove(&mut self, key: K) -> Option<V> {
        self.changes += 1;
        self.entries.remove(key)
    }

    /// Grows whenever something comes or goes.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    /// Lists what is added from now on. Lists can be nested.
    pub fn start_list(&mut self) {
        self.lists.push(Vec::new());
    }

    /// What was added since the last `start_list` that has not ended yet.
    pub fn end_list(&mut self) -> Vec<K> {
        self.lists.pop().unwrap_or_default()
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

#[cfg(test)]
mod tests {
    use slotmap::DefaultKey;

    use super::*;

    #[test]
    fn a_list_leaves_out_what_went_into_the_one_inside_it() {
        let mut registry: Registry<DefaultKey, u32> = Registry::default();
        registry.insert(0);
        registry.start_list();
        let first = registry.insert(1);
        registry.start_list();
        let inner = registry.insert(2);
        assert_eq!(registry.end_list(), [inner]);
        let last = registry.insert(3);
        assert_eq!(registry.end_list(), [first, last]);
        registry.insert(4);
        assert_eq!(registry.end_list(), []);
    }
}
