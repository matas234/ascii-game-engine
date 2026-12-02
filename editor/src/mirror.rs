// Characters that become each other when flipped left to right. Characters
// with no pair, such as letters, stay as they are, so text stays readable.
const HORIZONTAL_PAIRS: [(char, char); 28] = [
    ('/', '\\'),
    ('(', ')'),
    ('[', ']'),
    ('{', '}'),
    ('<', '>'),
    ('b', 'd'),
    ('p', 'q'),
    ('«', '»'),
    ('‹', '›'),
    ('←', '→'),
    ('↖', '↗'),
    ('↙', '↘'),
    ('◀', '▶'),
    ('┌', '┐'),
    ('└', '┘'),
    ('├', '┤'),
    ('╭', '╮'),
    ('╰', '╯'),
    ('╱', '╲'),
    ('▌', '▐'),
    ('▖', '▗'),
    ('▘', '▝'),
    ('▙', '▟'),
    ('▛', '▜'),
    ('▚', '▞'),
    ('◢', '◣'),
    ('◤', '◥'),
    ('⌐', '¬'),
];

/// The character that looks like `character` flipped left to right.
pub fn mirror_horizontal(character: char) -> char {
    for (left, right) in HORIZONTAL_PAIRS {
        if character == left {
            return right;
        }
        if character == right {
            return left;
        }
    }
    character
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrored_pairs_swap_both_ways() {
        assert_eq!(mirror_horizontal('/'), '\\');
        assert_eq!(mirror_horizontal('\\'), '/');
        assert_eq!(mirror_horizontal('┐'), '┌');
    }

    #[test]
    fn characters_without_a_pair_stay() {
        assert_eq!(mirror_horizontal('A'), 'A');
        assert_eq!(mirror_horizontal('|'), '|');
    }

    #[test]
    fn every_character_has_at_most_one_pair() {
        let mut seen = std::collections::HashSet::new();
        for (left, right) in HORIZONTAL_PAIRS {
            assert!(seen.insert(left) && seen.insert(right), "{left} {right}");
        }
    }
}
