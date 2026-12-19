//! A texture at every size it is drawn at. Shrinking is slow, so it happens where the
//! texture is loaded, which may be another thread.

use image::imageops::{FilterType, resize};
use image::{Rgb, Rgb32FImage};

/// Texels along each side of every texture on the graphics card. A glyph covers so many
/// pixels that more would not show.
pub(crate) const TEXTURE_SIDE: u32 = 512;
pub(crate) const TEXTURE_LEVELS: u32 = TEXTURE_SIDE.ilog2() + 1;

/// All levels as sRGB with alpha, the largest first. Averages light and not sRGB, which
/// would come out too dark.
pub(super) fn levels([width, height]: [u32; 2], texels: &[[u8; 3]]) -> Vec<u8> {
    let source = Rgb32FImage::from_fn(width, height, |x, y| {
        Rgb(texels[(y * width + x) as usize].map(to_linear))
    });
    let largest = resize(&source, TEXTURE_SIDE, TEXTURE_SIDE, FilterType::Triangle);
    let halved = |image: &Rgb32FImage| {
        let side = image.width() / 2;
        (side > 0).then(|| resize(image, side, side, FilterType::Triangle))
    };
    std::iter::successors(Some(largest), halved)
        .flat_map(|level| level.pixels().flat_map(packed).collect::<Vec<_>>())
        .collect()
}

fn packed(texel: &Rgb<f32>) -> [u8; 4] {
    let [red, green, blue] = texel.0.map(to_srgb);
    [red, green, blue, 255]
}

// The sRGB curve, from IEC 61966-2-1.
fn to_linear(value: u8) -> f32 {
    let value = f32::from(value) / 255.0;
    match value <= 0.04045 {
        true => value / 12.92,
        false => ((value + 0.055) / 1.055).powf(2.4),
    }
}

fn to_srgb(value: f32) -> u8 {
    let curved = match value <= 0.003_130_8 {
        true => value * 12.92,
        false => 1.055 * value.powf(1.0 / 2.4) - 0.055,
    };
    (curved.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_end_in_the_average_light() {
        let levels = levels([2, 2], &[[0; 3], [255; 3], [255; 3], [0; 3]]);
        let texels = (0..TEXTURE_LEVELS).map(|level| (TEXTURE_SIDE >> level).pow(2));
        assert_eq!(levels.len(), texels.sum::<u32>() as usize * 4);
        let last = &levels[levels.len() - 4..];
        // Half the light of white is 188 in sRGB.
        assert!(last[..3].iter().all(|&value| value.abs_diff(188) <= 1));
        assert_eq!(levels[..4], [0, 0, 0, 255]);
    }

    #[test]
    fn the_curve_goes_there_and_back() {
        assert!((0..=255).all(|value| to_srgb(to_linear(value)) == value));
    }
}
