use std::collections::HashMap;
use std::sync::Arc;

use image::imageops::{FilterType, resize};
use image::{Rgb, Rgb32FImage};

use super::gpu::Gpu;
use crate::asset::{Model, Texture};

/// Texels along each side of every layer. A glyph covers so many pixels that more
/// would not show.
const SIDE: u32 = 512;
const LEVELS: u32 = SIDE.ilog2() + 1;
/// The most layers that WebGPU promises. The first one is white.
const MOST_LAYERS: usize = 256;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("a world can have at most {} textures", MOST_LAYERS - 1)]
pub struct TooManyTextures;

/// Every model's texture as one layer of an array, so drawing never rebinds them.
/// Layer 0 is white, for parts without a texture.
pub(crate) struct TexturePool {
    /// All levels of each layer, the largest first.
    layers: Vec<Vec<u8>>,
    numbers: HashMap<*const Texture, u32>,
    /// Keeps the addresses in `numbers` from being used again.
    textures: Vec<Arc<Texture>>,
    array: wgpu::Texture,
}

impl TexturePool {
    pub fn new(gpu: &Gpu) -> Self {
        let white = vec![255; layer_bytes()];
        let pool = Self {
            layers: vec![white],
            numbers: HashMap::new(),
            textures: Vec::new(),
            array: array(gpu, 1),
        };
        pool.upload(gpu, 0);
        pool
    }

    /// Adds a model's textures the first time they are seen.
    pub fn add(&mut self, model: &Model) -> Result<(), TooManyTextures> {
        let textures = model
            .parts()
            .iter()
            .filter_map(|part| part.texture.as_ref());
        for texture in textures {
            let key = Arc::as_ptr(texture);
            if self.numbers.contains_key(&key) {
                continue;
            }
            if self.layers.len() == MOST_LAYERS {
                return Err(TooManyTextures);
            }
            self.numbers.insert(key, self.layers.len() as u32);
            self.layers.push(levels(texture));
            self.textures.push(texture.clone());
        }
        Ok(())
    }

    /// Uploads whatever was added since the last call, and tells whether `view` has to
    /// be bound again.
    pub fn upload_new(&mut self, gpu: &Gpu) -> bool {
        let room = self.array.depth_or_array_layers() as usize;
        if self.layers.len() <= room {
            return false;
        }
        let room = self.layers.len().next_power_of_two().min(MOST_LAYERS);
        self.array = array(gpu, room as u32);
        (0..self.layers.len()).for_each(|layer| self.upload(gpu, layer));
        true
    }

    pub fn view(&self) -> wgpu::TextureView {
        self.array.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
    }

    /// The layer with a part's texture.
    pub fn layer_of(&self, texture: Option<&Arc<Texture>>) -> u32 {
        let number =
            texture.and_then(|texture| self.numbers.get(&Arc::as_ptr(texture)));
        number.copied().unwrap_or(0)
    }

    fn upload(&self, gpu: &Gpu, layer: usize) {
        let mut rest = &self.layers[layer][..];
        for level in 0..LEVELS {
            let side = SIDE >> level;
            let (texels, smaller) = rest.split_at((side * side * 4) as usize);
            rest = smaller;
            let onto = wgpu::TexelCopyTextureInfo {
                texture: &self.array,
                mip_level: level,
                origin: wgpu::Origin3d {
                    z: layer as u32,
                    ..wgpu::Origin3d::ZERO
                },
                aspect: wgpu::TextureAspect::All,
            };
            let rows = wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(side * 4),
                rows_per_image: None,
            };
            gpu.queue.write_texture(onto, texels, rows, extent(side, 1));
        }
    }
}

fn layer_bytes() -> usize {
    (0..LEVELS)
        .map(|level| (SIDE >> level).pow(2) as usize * 4)
        .sum()
}

/// Every level of a texture. Averages light and not sRGB, which would come out too
/// dark.
fn levels(texture: &Texture) -> Vec<u8> {
    let [width, height] = texture.size();
    let texels = texture.texels();
    let source = Rgb32FImage::from_fn(width, height, |x, y| {
        Rgb(texels[(y * width + x) as usize].map(to_linear))
    });
    let largest = resize(&source, SIDE, SIDE, FilterType::Triangle);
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

fn array(gpu: &Gpu, layers: u32) -> wgpu::Texture {
    use wgpu::TextureUsages as Usage;
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("textures"),
        size: extent(SIDE, layers),
        mip_level_count: LEVELS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: Usage::TEXTURE_BINDING | Usage::COPY_DST,
        view_formats: &[],
    })
}

fn extent(side: u32, layers: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: side,
        height: side,
        depth_or_array_layers: layers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_end_in_the_average_light() {
        let texels = vec![[0; 3], [255; 3], [255; 3], [0; 3]];
        let texture = Texture::new([2, 2], texels).unwrap();
        let levels = levels(&texture);
        assert_eq!(levels.len(), layer_bytes());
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
