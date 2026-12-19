use std::fmt;
use std::path::Path;
use std::time::Duration;

use glam::{Vec2, Vec4};
use serde::Serialize;

use crate::colour::to_hex;
use crate::glyph::Glyph;

pub const FORMAT_VERSION: u32 = 1;

/// Glyph art written as a JSON asset. It always has at least one frame, and every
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
    NoFrames,
    ZeroDuration {
        frame: usize,
    },
    /// A glyph has a lower z than the glyph before it in the same frame.
    LayerOutOfOrder {
        frame: usize,
        id: u32,
    },
}

impl GlyphArt {
    /// Frames last whole milliseconds because the file stores milliseconds.
    ///
    /// Within a frame, z must never go down. The renderer draws glyphs in order
    /// and keeps a depth buffer, so a glyph listed after a higher one would be
    /// hidden behind its soft edges, leaving a dark outline.
    pub fn from_frames(frames: Vec<ArtFrame>) -> Result<Self, AssetError> {
        if frames.is_empty() {
            return Err(AssetError::NoFrames);
        }
        let too_short = |frame: &ArtFrame| frame.duration < Duration::from_millis(1);
        if let Some(frame) = frames.iter().position(too_short) {
            return Err(AssetError::ZeroDuration { frame });
        }
        for (index, frame) in frames.iter().enumerate() {
            check_layer_order(index, frame)?;
        }
        Ok(Self { frames })
    }

    pub fn frames(&self) -> &[ArtFrame] {
        &self.frames
    }

    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), AssetError> {
        std::fs::write(path, self.to_json())?;
        Ok(())
    }

    /// The asset as JSON, one glyph per line so files stay readable and diff well.
    /// The pivot is left at the origin, since positions are already relative to it.
    pub fn to_json(&self) -> String {
        let frames: Vec<String> = self.frames.iter().map(frame_json).collect();
        format!(
            "{{\n  \"version\": {FORMAT_VERSION},\n  \"frames\": [\n{}\n  ]\n}}\n",
            frames.join(",\n")
        )
    }
}

/// The box around the centres of `glyphs`, or `None` if there are none.
pub fn centre_bounds<'a>(
    glyphs: impl IntoIterator<Item = &'a ArtGlyph>,
) -> Option<(Vec2, Vec2)> {
    let centres = glyphs
        .into_iter()
        .map(|art_glyph| art_glyph.glyph.position.truncate());
    centres.fold(None, |found, centre| match found {
        None => Some((centre, centre)),
        Some((minimum, maximum)) => Some((minimum.min(centre), maximum.max(centre))),
    })
}

fn check_layer_order(index: usize, frame: &ArtFrame) -> Result<(), AssetError> {
    let out_of_order = frame
        .glyphs
        .windows(2)
        .find(|pair| pair[1].glyph.position.z < pair[0].glyph.position.z);
    match out_of_order {
        Some(pair) => Err(AssetError::LayerOutOfOrder {
            frame: index,
            id: pair[1].id,
        }),
        None => Ok(()),
    }
}

fn frame_json(frame: &ArtFrame) -> String {
    let glyphs: Vec<String> = frame
        .glyphs
        .iter()
        .map(|art_glyph| format!("      {}", glyph_json(art_glyph)))
        .collect();
    format!(
        "    {{ \"duration_ms\": {}, \"glyphs\": [\n{}\n    ]}}",
        frame.duration.as_millis(),
        glyphs.join(",\n")
    )
}

fn glyph_json(art_glyph: &ArtGlyph) -> String {
    serde_json::to_string(&GlyphFile::from_art_glyph(art_glyph))
        .expect("a glyph always serialises")
}

/// One glyph as written in the file. Colours are sRGB hex and rotation is in degrees.
/// Fields left at their defaults are not written.
#[derive(Serialize)]
struct GlyphFile {
    id: u32,
    char: char,
    pos: [f32; 3],
    #[serde(skip_serializing_if = "is_unit")]
    scale: f32,
    #[serde(skip_serializing_if = "is_zero")]
    rotation: f32,
    colour: String,
    #[serde(skip_serializing_if = "is_zero")]
    glow: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    glow_colour: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    background: Option<String>,
}

fn is_unit(value: &f32) -> bool {
    *value == 1.0
}

fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

impl GlyphFile {
    fn from_art_glyph(art_glyph: &ArtGlyph) -> Self {
        let glyph = &art_glyph.glyph;
        let custom_glow_colour = glyph.glow_colour != glyph.colour.truncate();
        let has_background = glyph.background != Vec4::ZERO;
        Self {
            id: art_glyph.id,
            char: glyph.character,
            pos: glyph.position.to_array(),
            scale: glyph.scale,
            rotation: glyph.rotation.to_degrees(),
            colour: to_hex(glyph.colour),
            glow: glyph.glow,
            glow_colour: custom_glow_colour
                .then(|| to_hex(glyph.glow_colour.extend(1.0))),
            background: has_background.then(|| to_hex(glyph.background)),
        }
    }
}

impl fmt::Display for AssetError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "cannot write asset: {error}"),
            Self::NoFrames => write!(formatter, "asset has no frames"),
            Self::ZeroDuration { frame } => {
                write!(formatter, "frame {frame} lasts 0 ms")
            }
            Self::LayerOutOfOrder { frame, id } => write!(
                formatter,
                "glyph {id} in frame {frame} has a lower z than the glyph before \
                 it; list glyphs from the lowest layer up"
            ),
        }
    }
}

impl std::error::Error for AssetError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<std::io::Error> for AssetError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    fn glyph_at(id: u32, z: f32, colour: Vec4) -> ArtGlyph {
        let glyph = Glyph::new('@', Vec3::new(0.0, 0.0, z), colour);
        ArtGlyph { id, glyph }
    }

    fn still(glyphs: Vec<ArtGlyph>) -> Result<GlyphArt, AssetError> {
        let duration = Duration::from_millis(150);
        GlyphArt::from_frames(vec![ArtFrame { duration, glyphs }])
    }

    #[test]
    fn writes_the_format_the_readme_describes() {
        let mut glyph = glyph_at(1, 0.0, Vec4::ONE);
        glyph.glyph.position = Vec3::new(0.0, 1.0, 0.0);
        glyph.glyph.glow = 0.6;
        let json = still(vec![glyph]).unwrap().to_json();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["version"], 1);
        let written = &value["frames"][0];
        assert_eq!(written["duration_ms"], 150);
        let glyph = &written["glyphs"][0];
        assert_eq!(glyph["id"], 1);
        assert_eq!(glyph["char"], "@");
        assert_eq!(glyph["pos"], serde_json::json!([0.0, 1.0, 0.0]));
        assert_eq!(glyph["colour"], "#ffffff");
        assert_eq!(glyph["glow"], 0.6_f32);
    }

    #[test]
    fn saving_leaves_out_default_fields() {
        let saved = still(vec![glyph_at(1, 0.0, Vec4::ONE)]).unwrap().to_json();
        for field in ["scale", "rotation", "glow", "background", "pivot"] {
            assert!(!saved.contains(field), "{field} in {saved}");
        }
    }

    #[test]
    fn saving_writes_custom_fields() {
        let mut glyph = glyph_at(1, 0.0, Vec4::new(1.0, 0.0, 0.0, 0.5));
        glyph.glyph.scale = 2.0;
        glyph.glyph.background = Vec4::new(0.0, 0.0, 1.0, 1.0);
        let saved = still(vec![glyph]).unwrap().to_json();
        assert!(saved.contains(r##""colour":"#ff000080""##), "{saved}");
        assert!(saved.contains(r#""scale":2.0"#), "{saved}");
        assert!(saved.contains(r##""background":"#0000ff""##), "{saved}");
    }

    #[test]
    fn from_frames_follows_the_file_rules() {
        let frame = |duration| ArtFrame {
            duration,
            glyphs: Vec::new(),
        };
        let too_short = vec![frame(Duration::from_micros(500))];
        assert!(matches!(
            GlyphArt::from_frames(too_short),
            Err(AssetError::ZeroDuration { frame: 0 })
        ));
        assert!(matches!(
            GlyphArt::from_frames(Vec::new()),
            Err(AssetError::NoFrames)
        ));
        let one_millisecond = vec![frame(Duration::from_millis(1))];
        assert!(GlyphArt::from_frames(one_millisecond).is_ok());
    }

    #[test]
    fn rejects_glyphs_listed_below_the_layer_before_them() {
        let glyph = |id, z| glyph_at(id, z, Vec4::ONE);
        let layers = [(1, 0.0), (2, 2.0), (3, 2.0), (4, 1.0)];
        let out_of_order = layers.map(|(id, z)| glyph(id, z)).to_vec();
        assert!(matches!(
            still(out_of_order),
            Err(AssetError::LayerOutOfOrder { frame: 0, id: 4 })
        ));
        let in_order = [(1, 0.0), (2, 2.0), (3, 2.0), (4, 3.0)];
        assert!(still(in_order.map(|(id, z)| glyph(id, z)).to_vec()).is_ok());
    }
}
