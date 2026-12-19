use super::gpu::Gpu;

pub(crate) const DEPTH_FORMAT: wgpu::TextureFormat =
    wgpu::TextureFormat::Depth32FloatStencil8;
pub(crate) const PICTURE_FORMAT: wgpu::TextureFormat =
    wgpu::TextureFormat::Rg11b10Ufloat;
pub(crate) const GLYPH_DEPTH_FORMAT: wgpu::TextureFormat =
    wgpu::TextureFormat::Depth32Float;

/// The formats of the hidden 3D render, in the order its shader writes them.
pub(crate) const SURFACE_FORMATS: [wgpu::TextureFormat; 4] = [
    wgpu::TextureFormat::R32Uint,
    wgpu::TextureFormat::Rgba8UnormSrgb,
    wgpu::TextureFormat::Rgba16Float,
    wgpu::TextureFormat::Rg32Float,
];

const BLOOM_LEVELS: u32 = 6;

/// In the picture, the character grid always starts on a multiple of this many pixels.
/// Passes at half size and less then see a still world the same way wherever the camera
/// goes.
pub(crate) const ALIGNMENT: u32 = 16;

/// Pixels drawn beyond each side of the screen and then cut off. Without them a glyph
/// whose middle is just outside would be missing.
pub(crate) const EDGE: u32 = 12 + ALIGNMENT / 2;

/// The textures that glyphs are drawn into, all made for one screen size.
pub(crate) struct Targets {
    /// The size of the screen with its edges.
    pub size: [u32; 2],
    /// What glyphs are tested against.
    pub glyph_depth: wgpu::TextureView,
    /// The finished glyphs before bloom.
    pub picture: wgpu::TextureView,
    /// Each half the size of the one before.
    pub bloom: Vec<wgpu::TextureView>,
}

impl Targets {
    pub fn new(gpu: &Gpu, size: [u32; 2]) -> Self {
        let size = size.map(|side| side.max(1) + 2 * EDGE);
        let halved = |level: u32| size.map(|side| side.div_ceil(1 << level).max(1));
        let target = |label, format, size| view(&texture(gpu, label, format, size));
        Self {
            size,
            glyph_depth: target("glyph depth", GLYPH_DEPTH_FORMAT, size),
            picture: target("picture", PICTURE_FORMAT, size),
            bloom: (1..=BLOOM_LEVELS)
                .map(|level| target("bloom", PICTURE_FORMAT, halved(level)))
                .collect(),
        }
    }
}

/// A texture to draw into and read from.
pub(super) fn texture(
    gpu: &Gpu,
    label: &str,
    format: wgpu::TextureFormat,
    [width, height]: [u32; 2],
) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

pub(super) fn view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}
