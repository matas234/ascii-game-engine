use std::iter::Peekable;
use std::str::Chars;

/// WGSL has no characters. This swaps `'#'` for the number the glyph atlas knows it
/// by, and `" .:#"` for a `Ramp` of such numbers.
pub(crate) fn replace_literals(
    source: &str,
    index_of: impl Fn(char) -> Option<u32>,
) -> Result<String, LiteralError> {
    source
        .lines()
        .enumerate()
        .map(|(row, line)| {
            replace_in_line(line, &index_of).map_err(|fault| LiteralError {
                line: row + 1,
                fault,
            })
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|lines| lines.join("\n"))
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("line {line}: {fault}")]
pub struct LiteralError {
    pub line: usize,
    pub fault: LiteralFault,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LiteralFault {
    #[error("the font has no `{0}`")]
    UnknownCharacter(char),
    #[error("a character or ramp is not closed")]
    Unclosed,
    #[error("a ramp has {0} characters; it needs 1 to {MOST_IN_RAMP}")]
    RampLength(usize),
}

/// Three 10-bit characters fit in a word, and a ramp has eight words.
const MOST_IN_RAMP: usize = 24;
const CHARACTERS_PER_WORD: usize = 3;

type IndexOf<'a> = &'a dyn Fn(char) -> Option<u32>;

fn replace_in_line(line: &str, index_of: IndexOf) -> Result<String, LiteralFault> {
    let mut replaced = String::with_capacity(line.len());
    let mut rest = line.chars().peekable();
    while let Some(character) = rest.next() {
        match character {
            '/' if rest.peek() == Some(&'/') => {
                // A comment may contain apostrophes.
                replaced.push('/');
                replaced.extend(rest.by_ref());
            }
            '\'' => {
                let literal = until_closed(&mut rest, '\'')?;
                replaced.push_str(&character_code(&literal, index_of)?);
            }
            '"' => {
                let literal = until_closed(&mut rest, '"')?;
                replaced.push_str(&ramp_code(&literal, index_of)?);
            }
            other => replaced.push(other),
        }
    }
    Ok(replaced)
}

/// Reads up to the closing quote. A backslash keeps its neighbour as it is when that
/// is a quote or a backslash, and stands for itself otherwise.
fn until_closed(
    rest: &mut Peekable<Chars>,
    quote: char,
) -> Result<Vec<char>, LiteralFault> {
    let mut literal = Vec::new();
    while let Some(character) = rest.next() {
        match (character, rest.peek().copied()) {
            ('\\', Some('\\')) => {
                rest.next();
                literal.push('\\');
            }
            ('\\', Some(next)) if next == quote && is_escape(rest, quote) => {
                rest.next();
                literal.push(quote);
            }
            (character, _) if character == quote => return Ok(literal),
            (character, _) => literal.push(character),
        }
    }
    Err(LiteralFault::Unclosed)
}

/// Tells `'\''`, an escaped quote, from `'\'`, a lone backslash. A ramp has to write
/// its last backslash twice.
fn is_escape(rest: &Peekable<Chars>, quote: char) -> bool {
    quote == '"' || rest.clone().nth(1) == Some(quote)
}

fn character_code(literal: &[char], index_of: IndexOf) -> Result<String, LiteralFault> {
    match literal {
        [character] => known(*character, index_of).map(|index| format!("{index}u")),
        _ => Err(LiteralFault::Unclosed),
    }
}

fn ramp_code(literal: &[char], index_of: IndexOf) -> Result<String, LiteralFault> {
    if literal.is_empty() || literal.len() > MOST_IN_RAMP {
        return Err(LiteralFault::RampLength(literal.len()));
    }
    let indices = literal
        .iter()
        .map(|&character| known(character, index_of))
        .collect::<Result<Vec<_>, _>>()?;
    let mut words = indices.chunks(CHARACTERS_PER_WORD).map(|three| {
        let shifted = three.iter().enumerate();
        shifted.fold(0, |word, (place, index)| word | index << (10 * place))
    });
    let mut four_words = || {
        let words: [u32; 4] = std::array::from_fn(|_| words.next().unwrap_or(0));
        words.map(|word| format!("{word}u")).join(", ")
    };
    let (low, high) = (four_words(), four_words());
    let count = indices.len();
    Ok(format!("Ramp({count}u, vec4u({low}), vec4u({high}))"))
}

fn known(character: char, index_of: IndexOf) -> Result<u32, LiteralFault> {
    index_of(character).ok_or(LiteralFault::UnknownCharacter(character))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ascii(character: char) -> Option<u32> {
        character.is_ascii().then_some(character as u32)
    }

    fn replaced(source: &str) -> String {
        replace_literals(source, ascii).unwrap()
    }

    #[test]
    fn characters_become_numbers() {
        assert_eq!(replaced("glyph_of('A', c)"), "glyph_of(65u, c)");
        assert_eq!(replaced(r"select('\', '/', x)"), "select(92u, 47u, x)");
        assert_eq!(replaced(r"'\\' + '\''"), "92u + 39u");
    }

    #[test]
    fn ramps_pack_three_characters_in_a_word() {
        let packed = 65 | 66 << 10 | 67 << 20;
        let expected =
            format!("Ramp(4u, vec4u({packed}u, 68u, 0u, 0u), vec4u(0u, 0u, 0u, 0u))");
        assert_eq!(replaced("\"ABCD\""), expected);
    }

    #[test]
    fn ramps_can_hold_quotes_and_backslashes() {
        let packed = 92 | 34 << 10 | 47 << 20;
        let ramp = replaced(r#"pick("\\\"/", x)"#);
        assert!(ramp.contains(&format!("{packed}u")), "{ramp}");
    }

    #[test]
    fn comments_keep_their_apostrophes() {
        let source = "let a = 1; // it's fine \"here";
        assert_eq!(replaced(source), source);
    }

    #[test]
    fn mistakes_name_their_line() {
        let error = replace_literals("ok\n'é'", ascii).unwrap_err();
        assert_eq!(error.line, 2);
        assert_eq!(error.fault, LiteralFault::UnknownCharacter('é'));
        let unclosed = replace_literals("\"abc", ascii).unwrap_err();
        assert_eq!(unclosed.fault, LiteralFault::Unclosed);
    }
}
