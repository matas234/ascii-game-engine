use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::gpu::Gpu;
use crate::asset::{TEXTURE_LEVELS, TEXTURE_SIDE, Texture, TextureKey};
use crate::scene::Models;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// The array doubles up to this many layers. Then it grows by as many each time.
const LARGEST_DOUBLING: u32 = 128;
/// Marks an item with one colour in place of a layer, as in `shaders/geometry.wgsl`.
const FLAT_COLOUR: u32 = 1 << 31;

/// Every model's texture as one layer of an array, so drawing never rebinds them.
/// Layer 0 is white, for parts without a texture.
pub(crate) struct TexturePool {
    array: wgpu::Texture,
    layers: HashMap<TextureKey, u32>,
    free: Vec<u32>,
    most_layers: u32,
    /// How many textures are drawn as one colour, because there is no room for them.
    without_room: usize,
}

impl TexturePool {
    pub fn new(gpu: &Gpu) -> Self {
        Self::with_most_layers(gpu, gpu.device.limits().max_texture_array_layers)
    }

    fn with_most_layers(gpu: &Gpu, most_layers: u32) -> Self {
        let pool = Self {
            array: gpu.device.create_texture(&descriptor(1)),
            layers: HashMap::new(),
            free: Vec::new(),
            most_layers,
            without_room: 0,
        };
        let texels = (0..TEXTURE_LEVELS).map(|level| (TEXTURE_SIDE >> level).pow(2));
        let white = vec![255; texels.sum::<u32>() as usize * 4];
        pool.upload(gpu, 0, &white);
        pool
    }

    /// Uploads new textures and makes room where others are gone. Tells whether `view`
    /// has to be bound again.
    pub fn update(&mut self, gpu: &Gpu, models: &Models) -> bool {
        let parts = models.values().flat_map(|stored| stored.model.parts());
        let textures = parts.filter_map(|part| part.texture.as_deref());
        self.hold(gpu, textures)
    }

    pub fn view(&self) -> wgpu::TextureView {
        self.array.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
    }

    /// The layer with a part's texture, or its average colour if there is no room.
    pub fn layer_of(&self, texture: Option<&Arc<Texture>>) -> u32 {
        let Some(texture) = texture else {
            return 0;
        };
        let [red, green, blue] = texture.average();
        let flat = FLAT_COLOUR | u32::from_le_bytes([red, green, blue, 0]);
        self.layers.get(&texture.key()).copied().unwrap_or(flat)
    }

    fn hold<'a>(
        &mut self,
        gpu: &Gpu,
        textures: impl Iterator<Item = &'a Texture>,
    ) -> bool {
        let mut used = HashSet::new();
        let textures: Vec<&Texture> = textures
            .filter(|texture| used.insert(texture.key()))
            .collect();
        let gone = self.layers.extract_if(|key, _| !used.contains(key));
        self.free.extend(gone.map(|(_, layer)| layer));
        let new = textures
            .into_iter()
            .filter(|texture| !self.layers.contains_key(&texture.key()));
        let new: Vec<&Texture> = new.collect();
        let has_grown = self.make_room(gpu, new.len());
        let without_room = new.len().saturating_sub(self.free.len());
        for texture in new {
            let Some(layer) = self.free.pop() else { break };
            self.upload(gpu, layer, texture.levels());
            self.layers.insert(texture.key(), layer);
        }
        self.report(without_room);
        has_grown
    }

    fn report(&mut self, without_room: usize) {
        if without_room > self.without_room {
            log::warn!("no room for {without_room} textures, drawn as one colour each");
        }
        self.without_room = without_room;
    }

    /// Tries to have this many free layers, and tells whether there is a new array.
    fn make_room(&mut self, gpu: &Gpu, wanted: usize) -> bool {
        let layers = self.array.depth_or_array_layers();
        let missing = wanted.saturating_sub(self.free.len()) as u32;
        let needed = layers + missing;
        let larger = needed
            .next_power_of_two()
            .min(needed.next_multiple_of(LARGEST_DOUBLING))
            .min(self.most_layers);
        if missing == 0 || larger <= layers {
            return false;
        }
        let Some(array) = try_array(gpu, larger) else {
            return false;
        };
        copy(gpu, &self.array, &array);
        self.array = array;
        self.free.extend((layers..larger).rev());
        true
    }

    fn upload(&self, gpu: &Gpu, layer: u32, levels: &[u8]) {
        let mut rest = levels;
        for level in 0..TEXTURE_LEVELS {
            let side = TEXTURE_SIDE >> level;
            let (texels, smaller) = rest.split_at((side * side * 4) as usize);
            rest = smaller;
            let onto = wgpu::TexelCopyTextureInfo {
                texture: &self.array,
                mip_level: level,
                origin: wgpu::Origin3d {
                    z: layer,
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

/// `None` if the graphics card has no memory left for it.
fn try_array(gpu: &Gpu, layers: u32) -> Option<wgpu::Texture> {
    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let array = gpu.device.create_texture(&descriptor(layers));
    let error = pollster::block_on(scope.pop());
    error.is_none().then_some(array)
}

fn copy(gpu: &Gpu, from: &wgpu::Texture, to: &wgpu::Texture) {
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    for level in 0..TEXTURE_LEVELS {
        let at = |texture| wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        };
        let size = extent(TEXTURE_SIDE >> level, from.depth_or_array_layers());
        encoder.copy_texture_to_texture(at(from), at(to), size);
    }
    gpu.queue.submit([encoder.finish()]);
}

fn descriptor(layers: u32) -> wgpu::TextureDescriptor<'static> {
    use wgpu::TextureUsages as Usage;
    wgpu::TextureDescriptor {
        label: Some("textures"),
        size: extent(TEXTURE_SIDE, layers),
        mip_level_count: TEXTURE_LEVELS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: Usage::TEXTURE_BINDING | Usage::COPY_DST | Usage::COPY_SRC,
        view_formats: &[],
    }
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

    fn grey(value: u8) -> Arc<Texture> {
        Arc::new(Texture::new([1, 1], vec![[value; 3]]).unwrap())
    }

    fn layers(pool: &TexturePool, textures: &[Arc<Texture>]) -> Vec<u32> {
        let layers = textures.iter().map(|texture| pool.layer_of(Some(texture)));
        layers.collect()
    }

    fn hold(pool: &mut TexturePool, gpu: &Gpu, textures: &[Arc<Texture>]) -> bool {
        pool.hold(gpu, textures.iter().map(Arc::as_ref))
    }

    #[test]
    fn equal_pictures_share_a_layer_and_old_layers_are_used_again() {
        let gpu = Gpu::headless().unwrap();
        let mut pool = TexturePool::new(&gpu);
        assert!(hold(&mut pool, &gpu, &[grey(1), grey(1), grey(2), grey(3)]));
        let before = layers(&pool, &[grey(1), grey(2), grey(3)]);
        assert_eq!(pool.array.depth_or_array_layers(), 4);
        // One goes and another one comes, so the array need not grow.
        assert!(!hold(&mut pool, &gpu, &[grey(1), grey(4), grey(3)]));
        assert_eq!(layers(&pool, &[grey(1), grey(4), grey(3)]), before);
    }

    #[test]
    fn a_texture_without_room_becomes_its_average_colour() {
        let gpu = Gpu::headless().unwrap();
        let mut pool = TexturePool::with_most_layers(&gpu, 3);
        let textures = [grey(10), grey(20), grey(30)];
        hold(&mut pool, &gpu, &textures);
        let [first, second, last] = layers(&pool, &textures)[..] else {
            panic!("expected three layers");
        };
        assert!(first < 3 && second < 3 && first != second);
        assert_eq!(last, FLAT_COLOUR | 0x1e_1e1e);
        assert_eq!(pool.without_room, 1);
        hold(&mut pool, &gpu, &textures[1..]);
        assert!(layers(&pool, &textures[1..]).iter().all(|&layer| layer < 3));
    }
}
