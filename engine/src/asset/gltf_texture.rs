use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use gltf::image::{Data, Format};

use super::{AssetError, Texture};

/// The images that colour some material, by their number in the file. Others, such as
/// normal maps, are not decoded.
pub fn read_textures(
    document: &gltf::Document,
    base: &Path,
    buffers: &[gltf::buffer::Data],
) -> Result<Vec<Option<Arc<Texture>>>, AssetError> {
    let used: BTreeSet<usize> = document
        .materials()
        .filter_map(|material| image_of(&material))
        .collect();
    let read = |image: gltf::Image| {
        if !used.contains(&image.index()) {
            return Ok(None);
        }
        let data = Data::from_source(image.source(), Some(base), buffers)?;
        let texture = Texture::new([data.width, data.height], texels(&data))?;
        Ok(Some(Arc::new(texture)))
    };
    document.images().map(read).collect()
}

/// The number of the image that colours a material.
pub fn image_of(material: &gltf::Material) -> Option<usize> {
    let info = material.pbr_metallic_roughness().base_color_texture()?;
    Some(info.texture().source().index())
}

fn texels(data: &Data) -> Vec<[u8; 3]> {
    let (channels, read): (usize, fn(&[u8]) -> u8) = match data.format {
        Format::R8 => (1, first_byte),
        Format::R8G8 => (2, first_byte),
        Format::R8G8B8 => (3, first_byte),
        Format::R8G8B8A8 => (4, first_byte),
        Format::R16 => (1, high_byte),
        Format::R16G16 => (2, high_byte),
        Format::R16G16B16 => (3, high_byte),
        Format::R16G16B16A16 => (4, high_byte),
        Format::R32G32B32FLOAT => (3, float_byte),
        Format::R32G32B32A32FLOAT => (4, float_byte),
    };
    let texel_bytes = data.pixels.len() / (data.width * data.height).max(1) as usize;
    let channel_bytes = (texel_bytes / channels).max(1);
    let texel = |bytes: &[u8]| {
        let channel = |at: usize| read(&bytes[at * channel_bytes..]);
        match channels {
            1 | 2 => [channel(0); 3],
            _ => [channel(0), channel(1), channel(2)],
        }
    };
    data.pixels
        .chunks_exact(channels * channel_bytes)
        .map(texel)
        .collect()
}

fn first_byte(channel: &[u8]) -> u8 {
    channel[0]
}

/// Of a 16-bit number in this machine's order.
fn high_byte(channel: &[u8]) -> u8 {
    (u16::from_ne_bytes([channel[0], channel[1]]) >> 8) as u8
}

fn float_byte(channel: &[u8]) -> u8 {
    let bytes = [channel[0], channel[1], channel[2], channel[3]];
    (f32::from_ne_bytes(bytes).clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(format: Format, pixels: Vec<u8>) -> Data {
        let (width, height) = (2, 1);
        Data {
            pixels,
            format,
            width,
            height,
        }
    }

    #[test]
    fn every_kind_of_image_becomes_rgb() {
        let alpha = data(Format::R8G8B8A8, vec![1, 2, 3, 9, 4, 5, 6, 9]);
        assert_eq!(texels(&alpha), [[1, 2, 3], [4, 5, 6]]);
        let grey = data(Format::R8G8, vec![7, 9, 8, 9]);
        assert_eq!(texels(&grey), [[7; 3], [8; 3]]);
        let wide = [0x1234_u16, 0xff00].map(u16::to_ne_bytes).concat();
        assert_eq!(texels(&data(Format::R16, wide)), [[0x12; 3], [0xff; 3]]);
    }
}
