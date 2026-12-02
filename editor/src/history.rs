// Each step holds a copy of every frame: about 4 MB for 50,000 glyphs.
const MAX_STEPS: usize = 50;

/// What an edit belongs to. Changes with the same key in a row undo together,
/// so a whole brush stroke, drag or colour change is one step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EditKey {
    /// A brush stroke, a drag that moves glyphs, or a run of typing.
    Gesture(u32),
    Glyph {
        frame: usize,
        index: usize,
    },
    Duration(usize),
    /// Always a step of its own.
    Single,
}

/// Earlier and later states for undo and redo.
pub struct History<State> {
    undo: Vec<State>,
    redo: Vec<State>,
    last_key: Option<EditKey>,
}

impl<State: Clone> History<State> {
    pub fn new() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            last_key: None,
        }
    }

    /// Call before changing `state`.
    pub fn record(&mut self, key: EditKey, state: &State) {
        let same_edit = key != EditKey::Single && self.last_key == Some(key);
        self.last_key = Some(key);
        if same_edit {
            return;
        }
        self.undo.push(state.clone());
        if self.undo.len() > MAX_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self, current: State) -> Option<State> {
        let previous = self.undo.pop()?;
        self.redo.push(current);
        self.last_key = None;
        Some(previous)
    }

    pub fn redo(&mut self, current: State) -> Option<State> {
        let next = self.redo.pop()?;
        self.undo.push(current);
        self.last_key = None;
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_with_the_same_key_undo_together() {
        let mut history = History::new();
        history.record(EditKey::Gesture(1), &0);
        history.record(EditKey::Gesture(1), &1);
        history.record(EditKey::Gesture(2), &2);
        assert_eq!(history.undo(3), Some(2));
        assert_eq!(history.undo(2), Some(0));
        assert_eq!(history.undo(0), None);
    }

    #[test]
    fn redo_restores_what_undo_took_and_a_new_edit_clears_it() {
        let mut history = History::new();
        history.record(EditKey::Single, &0);
        assert_eq!(history.undo(1), Some(0));
        assert_eq!(history.redo(0), Some(1));
        history.record(EditKey::Single, &1);
        assert_eq!(history.undo(2), Some(1));
        history.record(EditKey::Single, &1);
        assert_eq!(history.redo(5), None);
    }

    #[test]
    fn single_edits_never_merge() {
        let mut history = History::new();
        history.record(EditKey::Single, &0);
        history.record(EditKey::Single, &1);
        assert_eq!(history.undo(2), Some(1));
    }
}
