use std::sync::OnceLock;

use super::{CellSize, GlyphAtlas, glyph_atlas::BUNDLED_FONT};

fn bundled_atlas() -> Option<&'static GlyphAtlas> {
    static ATLAS: OnceLock<Option<GlyphAtlas>> = OnceLock::new();
    ATLAS
        .get_or_init(|| GlyphAtlas::build(BUNDLED_FONT).ok())
        .as_ref()
}

/// The characters sorted from least to most ink at the regular size. Characters the
/// engine cannot draw count as having no ink.
pub fn ramp_by_ink(characters: &str) -> String {
    let Some(atlas) = bundled_atlas() else {
        return characters.to_string();
    };
    let image = atlas.image(CellSize::Regular);
    let ink = |character: &char| {
        let index = atlas.characters().index_of(*character);
        index.and_then(|index| image.ink(index)).unwrap_or(0.0)
    };
    let mut sorted: Vec<char> = characters.chars().collect();
    sorted.sort_by(|a, b| ink(a).total_cmp(&ink(b)));
    sorted.into_iter().collect()
}
