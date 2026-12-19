/// One thing a shader reads or writes. Its place in a list is its `@binding`.
#[derive(Clone, Copy)]
pub(crate) enum Slot<'a> {
    Uniform(&'a wgpu::Buffer),
    Storage(&'a wgpu::Buffer),
    StorageMut(&'a wgpu::Buffer),
    Texture(&'a wgpu::TextureView),
    TextureArray(&'a wgpu::TextureView),
    /// A texture that can be loaded but not sampled, such as 32-bit floats.
    Exact(&'a wgpu::TextureView),
    Integers(&'a wgpu::TextureView),
    Depth(&'a wgpu::TextureView),
    Image(&'a wgpu::TextureView, wgpu::TextureFormat),
    Sampler(&'a wgpu::Sampler),
    ShadowSampler(&'a wgpu::Sampler),
}

/// A bind group with its layout. Equal layouts are compatible, so a group can be
/// made again for new buffers without rebuilding pipelines.
pub(crate) struct Bindings {
    pub layout: wgpu::BindGroupLayout,
    pub group: wgpu::BindGroup,
}

impl Bindings {
    /// For compute shaders.
    pub fn compute(device: &wgpu::Device, label: &str, slots: &[Slot]) -> Self {
        Self::new(device, label, wgpu::ShaderStages::COMPUTE, slots)
    }

    pub fn new(
        device: &wgpu::Device,
        label: &str,
        visibility: wgpu::ShaderStages,
        slots: &[Slot],
    ) -> Self {
        let numbered = || (0..).zip(slots);
        let entries: Vec<_> = numbered()
            .map(|(binding, slot)| wgpu::BindGroupLayoutEntry {
                binding,
                visibility,
                ty: slot.kind(),
                count: None,
            })
            .collect();
        let layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &entries,
            });
        let entries: Vec<_> = numbered()
            .map(|(binding, slot)| wgpu::BindGroupEntry {
                binding,
                resource: slot.resource(),
            })
            .collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &layout,
            entries: &entries,
        });
        Self { layout, group }
    }
}

impl<'a> Slot<'a> {
    fn kind(&self) -> wgpu::BindingType {
        use wgpu::{BufferBindingType as Buffer, TextureSampleType as Sample};
        use wgpu::{SamplerBindingType, TextureViewDimension as Dimension};
        match self {
            Self::Uniform(_) => buffer(Buffer::Uniform),
            Self::Storage(_) => buffer(Buffer::Storage { read_only: true }),
            Self::StorageMut(_) => buffer(Buffer::Storage { read_only: false }),
            Self::Texture(_) => {
                texture(Sample::Float { filterable: true }, Dimension::D2)
            }
            Self::TextureArray(_) => {
                texture(Sample::Float { filterable: true }, Dimension::D2Array)
            }
            Self::Exact(_) => {
                texture(Sample::Float { filterable: false }, Dimension::D2)
            }
            Self::Integers(_) => texture(Sample::Uint, Dimension::D2),
            Self::Depth(_) => texture(Sample::Depth, Dimension::D2),
            Self::Image(_, format) => wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: *format,
                view_dimension: Dimension::D2,
            },
            Self::Sampler(_) => {
                wgpu::BindingType::Sampler(SamplerBindingType::Filtering)
            }
            Self::ShadowSampler(_) => {
                wgpu::BindingType::Sampler(SamplerBindingType::Comparison)
            }
        }
    }

    fn resource(&self) -> wgpu::BindingResource<'a> {
        match *self {
            Self::Uniform(buffer)
            | Self::Storage(buffer)
            | Self::StorageMut(buffer) => buffer.as_entire_binding(),
            Self::Texture(view)
            | Self::TextureArray(view)
            | Self::Exact(view)
            | Self::Integers(view)
            | Self::Depth(view)
            | Self::Image(view, _) => wgpu::BindingResource::TextureView(view),
            Self::Sampler(sampler) | Self::ShadowSampler(sampler) => {
                wgpu::BindingResource::Sampler(sampler)
            }
        }
    }
}

fn buffer(ty: wgpu::BufferBindingType) -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

fn texture(
    sample_type: wgpu::TextureSampleType,
    view_dimension: wgpu::TextureViewDimension,
) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled: false,
    }
}
