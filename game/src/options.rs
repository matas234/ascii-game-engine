use std::path::PathBuf;
use std::str::FromStr;

use engine::prelude::*;

use crate::place::Place;

const USAGE: &str = "\
usage: game                        play
       game snapshot FILE [SHOT]   save a picture
       game benchmark [SHOT]       measure the frame time

SHOT: --size WIDTHxHEIGHT  --at X,Y  --walk X,Y  --seconds N  --zoom PIXELS
      --action jump|strike  --show sheet|wind  --wind STRENGTH
      --place courtyard|dungeon";

pub enum Mode {
    Play,
    Snapshot { file: PathBuf, shot: Shot },
    Benchmark(Shot),
}

/// What to draw without a window.
#[derive(Clone, Debug)]
pub struct Shot {
    pub size: [u32; 2],
    pub place: Place,
    /// Where the hero starts, if not at the level's start.
    pub at: Option<Vec2>,
    /// Keys held meanwhile: x is D or A, y is W or S.
    pub walk: Vec2,
    pub seconds: f32,
    pub pixels_per_metre: f32,
    /// What the hero keeps doing besides walking.
    pub action: Option<Action>,
    pub window: Option<Window>,
    /// Metres a second, if not the level's own.
    pub wind: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    Sheet,
    Wind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Jump,
    Strike,
}

#[derive(Debug, thiserror::Error)]
pub enum OptionError {
    #[error("unknown option {0}\n\n{USAGE}")]
    Unknown(String),
    #[error("{0} needs a value\n\n{USAGE}")]
    MissingValue(String),
    #[error("{value} is not a valid value for {option}\n\n{USAGE}")]
    BadValue { option: String, value: String },
}

impl Default for Shot {
    fn default() -> Self {
        Self {
            size: [1600, 900],
            place: Place::Courtyard,
            at: None,
            walk: Vec2::ZERO,
            seconds: 1.0,
            pixels_per_metre: 64.0,
            action: None,
            window: None,
            wind: None,
        }
    }
}

pub fn parse(mut words: impl Iterator<Item = String>) -> Result<Mode, OptionError> {
    let Some(command) = words.next() else {
        return Ok(Mode::Play);
    };
    match command.as_str() {
        "snapshot" => {
            let file = words.next().ok_or(OptionError::MissingValue(command))?;
            Ok(Mode::Snapshot {
                file: file.into(),
                shot: parse_shot(words)?,
            })
        }
        "benchmark" => Ok(Mode::Benchmark(parse_shot(words)?)),
        _ => Err(OptionError::Unknown(command)),
    }
}

fn parse_shot(mut words: impl Iterator<Item = String>) -> Result<Shot, OptionError> {
    let mut shot = Shot::default();
    while let Some(option) = words.next() {
        let Some(value) = words.next() else {
            return Err(OptionError::MissingValue(option));
        };
        set(&mut shot, &option, &value)?;
    }
    Ok(shot)
}

fn set(shot: &mut Shot, option: &str, value: &str) -> Result<(), OptionError> {
    let bad_value = || OptionError::BadValue {
        option: option.to_owned(),
        value: value.to_owned(),
    };
    let number = || value.parse().map_err(|_| bad_value());
    let point = || pair(value, ',').map(Vec2::from).ok_or_else(bad_value);
    match option {
        "--size" => shot.size = pair(value, 'x').ok_or_else(bad_value)?,
        "--place" => shot.place = place(value).ok_or_else(bad_value)?,
        "--at" => shot.at = Some(point()?),
        "--walk" => shot.walk = point()?,
        "--seconds" => shot.seconds = number()?,
        "--zoom" => shot.pixels_per_metre = number()?,
        "--show" => shot.window = Some(window(value).ok_or_else(bad_value)?),
        "--wind" => shot.wind = Some(number()?),
        "--action" => shot.action = Some(action(value).ok_or_else(bad_value)?),
        _ => return Err(OptionError::Unknown(option.to_owned())),
    }
    Ok(())
}

fn place(name: &str) -> Option<Place> {
    match name {
        "courtyard" => Some(Place::Courtyard),
        "dungeon" => Some(Place::Dungeon),
        _ => None,
    }
}

fn action(name: &str) -> Option<Action> {
    match name {
        "jump" => Some(Action::Jump),
        "strike" => Some(Action::Strike),
        _ => None,
    }
}

fn window(name: &str) -> Option<Window> {
    match name {
        "sheet" => Some(Window::Sheet),
        "wind" => Some(Window::Wind),
        _ => None,
    }
}

fn pair<T: FromStr>(value: &str, separator: char) -> Option<[T; 2]> {
    let (first, second) = value.split_once(separator)?;
    Some([first.parse().ok()?, second.parse().ok()?])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> impl Iterator<Item = String> {
        line.split_whitespace().map(str::to_owned)
    }

    #[test]
    fn a_shot_keeps_the_defaults_it_does_not_mention() {
        let parsed = parse(words("snapshot a.png --size 640x360 --at -4,1"));
        let Ok(Mode::Snapshot { shot, .. }) = parsed else {
            panic!("expected a snapshot");
        };
        assert_eq!(shot.size, [640, 360]);
        assert_eq!(shot.at, Some(vec2(-4.0, 1.0)));
        assert_eq!(shot.seconds, Shot::default().seconds);
    }

    #[test]
    fn mistakes_are_named() {
        let error = |line| parse(words(line)).err();
        let unknown = error("benchmark --colour red");
        assert!(matches!(unknown, Some(OptionError::Unknown(_))));
        let bad = error("benchmark --size wide");
        assert!(matches!(bad, Some(OptionError::BadValue { .. })));
    }
}
