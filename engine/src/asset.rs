use std::fmt;
use std::path::Path;
use std::time::Duration;

use glam::{Vec2, Vec3, Vec4};
use serde::Deserialize;

use crate::colour::parse_hex;
use crate::glyph::Glyph;

pub const FORMAT_VERSION: u32 = 1;

/// Glyph art loaded from a JSON asset. It always has at least one frame, and every
/// frame lasts longer than zero. Glyph positions are relative to the asset's pivot.
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphArt {
    frames: Vec<ArtFrame>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArtFrame {
    pub duration: Duration,
    pub glyphs: Vec<ArtGlyph>,
}

/// A glyph and its id, which stays the same for the same glyph across frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArtGlyph {
    pub id: u32,
    pub glyph: Glyph,
}

#[derive(Debug)]
pub enum AssetError {
    Io(std::io::Error),
    Json(serde_json::Error),
    UnsupportedVersion(u32),
    NoFrames,
    ZeroDuration { frame: usize },
    InvalidColour(String),
}

impl GlyphArt {
    pub fn load(path: impl AsRef<Path>) -> Result<Self, AssetError> {
        Self::parse(&std::fs::read_to_string(path)?)
    }

    pub fn parse(json: &str) -> Result<Self, AssetError> {
        let header: VersionHeader = serde_json::from_str(json)?;
        if header.version != FORMAT_VERSION {
            return Err(AssetError::UnsupportedVersion(header.version));
        }
        let file: ArtFile = serde_json::from_str(json)?;
        if file.frames.is_empty() {
            return Err(AssetError::NoFrames);
        }
        let pivot = Vec2::from(file.pivot);
        let frames = file
            .frames
            .into_iter()
            .enumerate()
            .map(|(index, frame)| frame.into_frame(index, pivot))
            .collect::<Result<_, _>>()?;
        Ok(Self { frames })
    }

    pub fn frames(&self) -> &[ArtFrame] {
        &self.frames
    }
}

#[derive(Deserialize)]
struct VersionHeader {
    version: u32,
}

/// The whole file. `version` was already checked, but it must be listed here
/// because unknown fields are rejected.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArtFile {
    #[serde(rename = "version")]
    _version: u32,
    #[serde(default)]
    pivot: [f32; 2],
    frames: Vec<FrameFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameFile {
    duration_ms: u64,
    glyphs: Vec<GlyphFile>,
}

/// One glyph as written in the file. Colours are sRGB hex and rotation is in degrees.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GlyphFile {
    id: u32,
    char: char,
    pos: [f32; 3],
    #[serde(default = "unit_scale")]
    scale: f32,
    #[serde(default)]
    rotation: f32,
    colour: String,
    #[serde(default)]
    glow: f32,
    glow_colour: Option<String>,
    background: Option<String>,
}

fn unit_scale() -> f32 {
    1.0
}

impl FrameFile {
    fn into_frame(self, index: usize, pivot: Vec2) -> Result<ArtFrame, AssetError> {
        if self.duration_ms == 0 {
            return Err(AssetError::ZeroDuration { frame: index });
        }
        let glyphs = self
            .glyphs
            .into_iter()
            .map(|glyph| glyph.into_art_glyph(pivot))
            .collect::<Result<_, _>>()?;
        Ok(ArtFrame {
            duration: Duration::from_millis(self.duration_ms),
            glyphs,
        })
    }
}

impl GlyphFile {
    fn into_art_glyph(self, pivot: Vec2) -> Result<ArtGlyph, AssetError> {
        let colour = colour_from(&self.colour)?;
        let position = Vec3::from(self.pos) - pivot.extend(0.0);
        let mut glyph = Glyph::new(self.char, position, colour);
        glyph.scale = self.scale;
        glyph.rotation = self.rotation.to_radians();
        glyph.glow = self.glow;
        glyph.glow_colour =
            optional_colour(self.glow_colour.as_deref(), colour)?.truncate();
        glyph.background = optional_colour(self.background.as_deref(), Vec4::ZERO)?;
        Ok(ArtGlyph { id: self.id, glyph })
    }
}

fn colour_from(text: &str) -> Result<Vec4, AssetError> {
    parse_hex(text).ok_or_else(|| AssetError::InvalidColour(text.to_owned()))
}

fn optional_colour(text: Option<&str>, default: Vec4) -> Result<Vec4, AssetError> {
    text.map_or(Ok(default), colour_from)
}

impl fmt::Display for AssetError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "cannot read asset: {error}"),
            Self::Json(error) => write!(formatter, "invalid asset JSON: {error}"),
            Self::UnsupportedVersion(version) => write!(
                formatter,
                "asset version {version} is not supported (expected {FORMAT_VERSION})"
            ),
            Self::NoFrames => write!(formatter, "asset has no frames"),
            Self::ZeroDuration { frame } => {
                write!(formatter, "frame {frame} lasts 0 ms")
            }
            Self::InvalidColour(text) => write!(formatter, "invalid colour {text:?}"),
        }
    }
}

impl std::error::Error for AssetError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Json(error) => Some(error),
            _ => None,
        }
    }
}

impl From<std::io::Error> for AssetError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for AssetError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const README_EXAMPLE: &str = r##"{
      "version": 1,
      "pivot": [0.0, 0.0],
      "frames": [
        { "duration_ms": 150, "glyphs": [
          { "id": 1, "char": "@", "pos": [0.0, 1.0, 0.0],
            "colour": "#ffcc00", "glow": 0.6 },
          { "id": 2, "char": "/", "pos": [-0.5, 0.0, 0.0], "colour": "#aaaaaa" }
        ]}
      ]
    }"##;

    fn with_glyph(glyph_fields: &str) -> String {
        format!(
            r#"{{ "version": 1, "frames": [ {{ "duration_ms": 100, "glyphs": [
                {{ "id": 1, "char": "x", "pos": [0, 0, 0], {glyph_fields} }} ] }} ] }}"#
        )
    }

    fn first_glyph(json: &str) -> Glyph {
        GlyphArt::parse(json).unwrap().frames()[0].glyphs[0].glyph
    }

    #[test]
    fn parses_the_readme_example() {
        let art = GlyphArt::parse(README_EXAMPLE).unwrap();
        let frame = &art.frames()[0];
        assert_eq!(frame.duration, Duration::from_millis(150));
        assert_eq!(frame.glyphs[0].id, 1);
        assert_eq!(frame.glyphs[0].glyph.character, '@');
        assert_eq!(frame.glyphs[0].glyph.glow, 0.6);
        assert_eq!(frame.glyphs[1].glyph.position, Vec3::new(-0.5, 0.0, 0.0));
    }

    #[test]
    fn positions_are_relative_to_the_pivot() {
        let json =
            README_EXAMPLE.replace("\"pivot\": [0.0, 0.0]", "\"pivot\": [1.0, 2.0]");
        assert_eq!(first_glyph(&json).position, Vec3::new(-1.0, -1.0, 0.0));
    }

    #[test]
    fn applies_defaults_and_converts_rotation_to_radians() {
        let glyph =
            first_glyph(&with_glyph(r##""colour": "#ffffff", "rotation": 90"##));
        assert_eq!(glyph.scale, 1.0);
        assert!((glyph.rotation - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(glyph.background, Vec4::ZERO);
        assert_eq!(glyph.glow_colour, Vec3::ONE);
    }

    #[test]
    fn rejects_other_versions() {
        let json = README_EXAMPLE.replace("\"version\": 1", "\"version\": 2");
        let result = GlyphArt::parse(&json);
        assert!(matches!(result, Err(AssetError::UnsupportedVersion(2))));
    }

    #[test]
    fn rejects_invalid_content() {
        let bad_colour = with_glyph(r#""colour": "red""#);
        let unknown_field = with_glyph(r##""colour": "#ffffff", "colr": "#000000""##);
        let no_frames = r#"{ "version": 1, "frames": [] }"#;
        let zero_duration = README_EXAMPLE.replace("150", "0");
        let bad_colour_result = GlyphArt::parse(&bad_colour);
        assert!(matches!(
            bad_colour_result,
            Err(AssetError::InvalidColour(_))
        ));
        let unknown_field_result = GlyphArt::parse(&unknown_field);
        assert!(matches!(unknown_field_result, Err(AssetError::Json(_))));
        assert!(matches!(
            GlyphArt::parse(no_frames),
            Err(AssetError::NoFrames)
        ));
        let zero_duration_result = GlyphArt::parse(&zero_duration);
        assert!(matches!(
            zero_duration_result,
            Err(AssetError::ZeroDuration { frame: 0 })
        ));
    }
}
