use super::gpu::Gpu;

pub(crate) const DEPTH_FORMAT: wgpu::TextureFormat =
    wgpu::TextureFormat::Depth32FloatStencil8;
pub(crate) const PICTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub(crate) const HALO_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

/// The formats of the hidden 3D render, in the order its shader writes them.
pub(crate) const SURFACE_FORMATS: [wgpu::TextureFormat; 4] = [
    wgpu::TextureFormat::R32Uint,
    wgpu::TextureFormat::Rgba8UnormSrgb,
    wgpu::TextureFormat::Rgba16Float,
    wgpu::TextureFormat::Rg32Float,
];

const BLOOM_LEVELS: u32 = 6;

/// The world's origin always lands on a multiple of this many pixels. Passes at half
/// size and less then see a still world the same way wherever the camera goes.
pub(crate) const ALIGNMENT: u32 = 16;

/// Pixels drawn beyond each side of the screen and then cut off. Without them a glyph
/// whose middle is just outside would be missing.
pub(crate) const EDGE: u32 = 12 + ALIGNMENT / 2;

/// The textures a frame is drawn through, all made for one screen size.
pub(crate) struct Targets {
    /// The size of the screen with its edges.
    pub size: [u32; 2],
    /// The hidden render: item, colour, normal and uv.
    pub surfaces: [wgpu::TextureView; 4],
    pub depth: wgpu::TextureView,
    /// The same texture without its stencil, for shaders.
    pub depth_only: wgpu::TextureView,
    pub halo: wgpu::TextureView,
    /// The finished glyphs before bloom.
    pub picture: wgpu::TextureView,
    /// Each half the size of the one before.
    pub bloom: Vec<wgpu::TextureView>,
}

impl Targets {
    pub fn new(gpu: &Gpu, size: [u32; 2]) -> Self {
        let size = size.map(|side| side.max(1) + 2 * EDGE);
        let halved = |level: u32| size.map(|side| side.div_ceil(1 << level).max(1));
        let target = |label, format, size| {
            let usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
            view(&texture(gpu, label, format, size, usage))
        };
        let depth = texture(
            gpu,
            "depth",
            DEPTH_FORMAT,
            size,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let halo = texture(
            gpu,
            "halo",
            HALO_FORMAT,
            halved(1),
            wgpu::TextureUsages::STORAGE_BINDING,
        );
        Self {
            size,
            surfaces: SURFACE_FORMATS.map(|format| target("surfaces", format, size)),
            depth: view(&depth),
            depth_only: depth.create_view(&wgpu::TextureViewDescriptor {
                aspect: wgpu::TextureAspect::DepthOnly,
                ..Default::default()
            }),
            halo: view(&halo),
            picture: target("picture", PICTURE_FORMAT, size),
            bloom: (1..=BLOOM_LEVELS)
                .map(|level| target("bloom", PICTURE_FORMAT, halved(level)))
                .collect(),
        }
    }
}

fn texture(
    gpu: &Gpu,
    label: &str,
    format: wgpu::TextureFormat,
    [width, height]: [u32; 2],
    usage: wgpu::TextureUsages,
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
        usage: usage | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

fn view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}
