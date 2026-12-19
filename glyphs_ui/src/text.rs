use std::borrow::Cow;

use bevy::math::Vec3;

use glyphs::picture::Ink;

/// Some words in one ink. A plain `&str` or `String` works in its place wherever the
/// ink around it will do.
#[derive(Clone, Debug)]
pub struct Text<'a> {
    pub(super) words: Cow<'a, str>,
    pub(super) ink: Option<Ink>,
    pub(super) widest: Option<u16>,
}

impl<'a> Text<'a> {
    pub fn new(words: impl Into<Cow<'a, str>>) -> Self {
        Self {
            words: words.into(),
            ink: None,
            widest: None,
        }
    }

    pub fn ink(self, ink: Ink) -> Self {
        Self {
            ink: Some(ink),
            ..self
        }
    }

    /// Linear RGB, without glow.
    pub fn coloured(self, colour: Vec3) -> Self {
        self.ink(Ink::new(colour))
    }

    /// Starts new rows between words so that none is wider than this many cells, or
    /// than the room there is. Text that does not wrap is cut off at the edge.
    pub fn wrapped(self, widest: u16) -> Self {
        Self {
            widest: Some(widest.max(1)),
            ..self
        }
    }
}

impl<'a> From<&'a str> for Text<'a> {
    fn from(words: &'a str) -> Self {
        Self::new(words)
    }
}

impl<'a> From<&'a String> for Text<'a> {
    fn from(words: &'a String) -> Self {
        Self::new(words.as_str())
    }
}

impl From<String> for Text<'_> {
    fn from(words: String) -> Self {
        Self::new(words)
    }
}

/// The rows of a text. `width` is given if it wraps.
pub(super) fn rows(text: &str, width: Option<usize>) -> impl Iterator<Item = &str> {
    text.lines().flat_map(move |line| {
        let mut rest = Some(line);
        std::iter::from_fn(move || {
            let (row, after) = match width {
                Some(width) => first_row(rest?, width.max(1)),
                None => (rest?, None),
            };
            rest = after;
            Some(row)
        })
    })
}

/// Splits off what fits, after the last space if there is one.
fn first_row(line: &str, width: usize) -> (&str, Option<&str>) {
    let Some((end, next)) = line.char_indices().nth(width) else {
        return (line, None);
    };
    if next == ' ' {
        return (&line[..end], Some(line[end..].trim_start()));
    }
    match line[..end].rfind(' ') {
        Some(space) => (&line[..space], Some(line[space..].trim_start())),
        None => (&line[..end], Some(&line[end..])),
    }
}

pub(super) fn cells_in(row: &str) -> i32 {
    row.chars().count() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrapped(text: &str, width: usize) -> Vec<&str> {
        rows(text, Some(width)).collect()
    }

    #[test]
    fn text_wraps_between_words() {
        let text = "a blade of old iron";
        assert_eq!(wrapped(text, 10), ["a blade of", "old iron"]);
        assert_eq!(wrapped(text, 9), ["a blade", "of old", "iron"]);
    }

    #[test]
    fn words_longer_than_a_row_are_split() {
        assert_eq!(wrapped("é-longest", 4), ["é-lo", "nges", "t"]);
    }

    #[test]
    fn line_breaks_and_empty_rows_stay() {
        assert_eq!(wrapped("one\n\ntwo", 10), ["one", "", "two"]);
        assert_eq!(rows("one two\nthree", None).count(), 2);
    }
}
