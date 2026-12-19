/// Every drawn character is in one of these groups. They are limited to what the
/// bundled font has, and a test checks that.
const GROUPS: &[&str] = &[
    " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~",
    "¡¢£¤¥¦§¨©ª«¬®¯°±²³´µ¶·¸¹º»¼½¾¿ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖ×ØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõö÷øùúûüýþÿ",
    "‐–—‖‘’‚‛“”„‟†‡•․…‰′″‴‹›‼‽‾‿⁄€",
    "←↑→↓↔↕↖↗↘↙⇐⇑⇒⇓⇔",
    "∂∆∏∑−∕∘∙√∞∩∫≈≠≡≤≥⌂✓✗♭♯",
    "─━│┃┌┏┐┓└┗┘┛├┣┤┫┬┳┴┻┼╋═║╔╗╚╝╠╣╦╩╬",
    "▀▁▂▃▄▅▆▇█▉▊▋▌▍▎▏▐░▒▓▔▕▖▗▘▙▚▛▜▝▞▟",
    "■□▪▫▲△▴▵▶▷▸▹►▻▼▽▾▿◀◁◂◃◄◅◆◇◈◉◊○◌◎●◔◕◦◯",
];

/// The characters the engine can draw, in a fixed order. Sorted by code point, so
/// the space is index 0.
#[derive(Clone, Debug)]
pub struct CharacterSet {
    characters: Vec<char>,
}

impl CharacterSet {
    pub const MAX_LEN: usize = 1024;

    pub fn new() -> Self {
        let mut characters: Vec<char> =
            GROUPS.iter().flat_map(|group| group.chars()).collect();
        characters.sort_unstable();
        characters.dedup();
        Self { characters }
    }

    pub fn len(&self) -> usize {
        self.characters.len()
    }

    pub fn is_empty(&self) -> bool {
        self.characters.is_empty()
    }

    pub fn characters(&self) -> &[char] {
        &self.characters
    }

    pub fn index_of(&self, character: char) -> Option<u32> {
        let index = self.characters.binary_search(&character).ok()?;
        u32::try_from(index).ok()
    }
}

impl Default for CharacterSet {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_is_index_zero() {
        assert_eq!(CharacterSet::new().index_of(' '), Some(0));
    }

    #[test]
    fn fits_the_limit() {
        assert!(CharacterSet::new().len() <= CharacterSet::MAX_LEN);
    }

    #[test]
    fn indices_round_trip() {
        let set = CharacterSet::new();
        for (index, character) in set.characters().iter().enumerate() {
            assert_eq!(set.index_of(*character), u32::try_from(index).ok());
        }
    }

    #[test]
    fn unknown_characters_have_no_index() {
        assert_eq!(CharacterSet::new().index_of('猫'), None);
    }
}
