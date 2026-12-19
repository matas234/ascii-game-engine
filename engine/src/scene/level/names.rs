use std::collections::{BTreeMap, HashMap};

/// Finds things by name. A name that is taken gets a number, as in Blender.
#[derive(Clone)]
pub(super) struct Names<K> {
    keys: BTreeMap<String, K>,
    /// The last number given to each name.
    numbers: HashMap<String, u32>,
}

/// A list of things with a name each.
#[derive(Clone)]
pub(super) struct Named<T> {
    names: Names<usize>,
    things: Vec<T>,
}

impl<K> Default for Names<K> {
    fn default() -> Self {
        Self {
            keys: BTreeMap::new(),
            numbers: HashMap::new(),
        }
    }
}

impl<K: Copy> Names<K> {
    /// The result is the name that the thing got.
    pub fn add(&mut self, name: String, key: K) -> String {
        let name = match self.keys.contains_key(&name) {
            true => self.numbered(without_number(&name)),
            false => name,
        };
        self.keys.insert(name.clone(), key);
        name
    }

    pub fn remove(&mut self, name: &str) {
        self.keys.remove(name);
    }

    pub fn get(&self, name: &str) -> Option<K> {
        self.keys.get(name).copied()
    }

    /// In the order of their names.
    pub fn starting_with(&self, prefix: &str) -> impl Iterator<Item = K> {
        self.keys
            .range(prefix.to_owned()..)
            .take_while(move |(name, _)| name.starts_with(prefix))
            .map(|(_, &key)| key)
    }

    fn numbered(&mut self, name: &str) -> String {
        let last = self.numbers.entry(name.to_owned()).or_insert(0);
        loop {
            *last += 1;
            let numbered = format!("{name}.{last:03}");
            if !self.keys.contains_key(&numbered) {
                return numbered;
            }
        }
    }
}

/// `barrel` for `barrel.001`.
fn without_number(name: &str) -> &str {
    let is_number = |ending: &str| {
        ending.len() >= 3 && ending.bytes().all(|byte| byte.is_ascii_digit())
    };
    match name.rsplit_once('.') {
        Some((rest, ending)) if is_number(ending) => rest,
        _ => name,
    }
}

impl<T> Default for Named<T> {
    fn default() -> Self {
        Self {
            names: Names::default(),
            things: Vec::new(),
        }
    }
}

impl<T> Named<T> {
    pub fn add(&mut self, name: String, thing: T) {
        self.names.add(name, self.things.len());
        self.things.push(thing);
    }

    /// The thing's place in `iter`.
    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.names.get(name)
    }

    pub fn get(&self, name: &str) -> Option<&T> {
        self.things.get(self.names.get(name)?)
    }

    /// In the order of their names.
    pub fn starting_with(&self, prefix: &str) -> impl Iterator<Item = &T> {
        let indices = self.names.starting_with(prefix);
        indices.filter_map(|index| self.things.get(index))
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.things.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(names: &[&str]) -> Vec<String> {
        let mut all = Names::default();
        let names = names.iter().map(|name| all.add((*name).to_owned(), ()));
        names.collect()
    }

    #[test]
    fn a_name_that_is_taken_gets_the_next_free_number() {
        let given = named(&["barrel", "barrel", "barrel.002", "barrel", "barrel.001"]);
        let wanted = [
            "barrel",
            "barrel.001",
            "barrel.002",
            "barrel.003",
            "barrel.004",
        ];
        assert_eq!(given, wanted);
    }

    #[test]
    fn a_short_ending_is_part_of_the_name() {
        assert_eq!(named(&["spawn.1", "spawn.1"]), ["spawn.1", "spawn.1.001"]);
    }

    #[test]
    fn a_prefix_finds_all_in_order() {
        let mut lamps = Named::default();
        for (name, number) in [("Lamp", 1), ("Moon", 2), ("Lamp", 3), ("Lam", 4)] {
            lamps.add(name.to_owned(), number);
        }
        assert!(lamps.starting_with("Lamp").eq(&[1, 3]));
        assert_eq!(lamps.get("Lamp.001"), Some(&3));
    }
}
