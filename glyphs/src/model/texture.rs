use std::hash::{DefaultHasher, Hash, Hasher};

use super::texture_levels::levels;

/// A picture that gives a model's faces their colour.
#[derive(Clone, PartialEq)]
pub struct Texture {
    size: [u32; 2],
    texels: Vec<[u8; 3]>,
    /// What the graphics card gets.
    levels: Vec<u8>,
    key: TextureKey,
}

/// The same for equal pictures, also when they come from different files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct TextureKey(u64);

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("a texture of {size:?} texels was given {count}")]
pub struct TextureError {
    pub size: [u32; 2],
    pub count: usize,
}

impl Texture {
    /// Texels are sRGB, row by row from the top left corner.
    pub fn new(size: [u32; 2], texels: Vec<[u8; 3]>) -> Result<Self, TextureError> {
        let count = texels.len();
        let expected = size[0] as usize * size[1] as usize;
        if count == 0 || count != expected {
            return Err(TextureError { size, count });
        }
        let mut hasher = DefaultHasher::new();
        size.hash(&mut hasher);
        bytemuck::cast_slice::<_, u8>(&texels).hash(&mut hasher);
        Ok(Self {
            size,
            levels: levels(size, &texels),
            texels,
            key: TextureKey(hasher.finish()),
        })
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    pub fn texels(&self) -> &[[u8; 3]] {
        &self.texels
    }

    pub(crate) fn levels(&self) -> &[u8] {
        &self.levels
    }

    pub(crate) fn key(&self) -> TextureKey {
        self.key
    }

    /// The mean colour in sRGB, which is all of the smallest level.
    pub(crate) fn average(&self) -> [u8; 3] {
        match self.levels.last_chunk::<4>() {
            Some(&[red, green, blue, _]) => [red, green, blue],
            None => [255; 3],
        }
    }
}

impl std::fmt::Debug for Texture {
    fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        let [width, height] = self.size;
        write!(out, "Texture({width}x{height})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_texture_needs_every_texel() {
        let grey = [128; 3];
        assert!(Texture::new([2, 3], vec![grey; 6]).is_ok());
        let error = Texture::new([2, 3], vec![grey; 5]);
        assert_eq!(
            error,
            Err(TextureError {
                size: [2, 3],
                count: 5
            })
        );
        assert!(Texture::new([0, 0], Vec::new()).is_err());
    }
}
