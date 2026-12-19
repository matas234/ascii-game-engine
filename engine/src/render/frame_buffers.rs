use super::bindings::{Bindings, Slot};
use super::frame_layout::FrameUniform;
use super::frame_scene::FrameScene;
use super::gpu::Gpu;
use super::growing_buffer::GrowingBuffer;

/// What every shader may read about the frame, as bind group 0.
pub(crate) struct FrameBuffers {
    uniform: GrowingBuffer,
    items: GrowingBuffer,
    materials: GrowingBuffer,
    settings: GrowingBuffer,
    lights: GrowingBuffer,
    joints: GrowingBuffer,
    images: FrameImages,
    pub bindings: Bindings,
}

/// The pictures that shaders sample, and how.
struct FrameImages {
    field_layers: wgpu::TextureView,
    sampler: wgpu::Sampler,
    textures: wgpu::TextureView,
    repeat_sampler: wgpu::Sampler,
}

impl FrameBuffers {
    pub fn new(
        gpu: &Gpu,
        field_layers: wgpu::TextureView,
        textures: wgpu::TextureView,
    ) -> Self {
        let storage =
            |label| GrowingBuffer::new(gpu, label, wgpu::BufferUsages::STORAGE);
        let mut uniform = GrowingBuffer::new(gpu, "frame", wgpu::BufferUsages::UNIFORM);
        uniform.write(gpu, &[<FrameUniform as bytemuck::Zeroable>::zeroed()]);
        let [items, materials, settings] =
            ["items", "materials", "settings"].map(storage);
        let [lights, joints] = ["lights", "joints"].map(storage);
        let images = FrameImages {
            field_layers,
            sampler: sampler(gpu, wgpu::AddressMode::ClampToEdge),
            textures,
            repeat_sampler: sampler(gpu, wgpu::AddressMode::Repeat),
        };
        let bindings = bind(
            gpu,
            [&uniform, &items, &materials, &settings, &lights, &joints],
            &images,
        );
        Self {
            uniform,
            items,
            materials,
            settings,
            lights,
            joints,
            images,
            bindings,
        }
    }

    /// Uploads a frame. `textures` is given when there is a new array of them.
    pub fn write(
        &mut self,
        gpu: &Gpu,
        scene: &FrameScene,
        textures: Option<wgpu::TextureView>,
    ) {
        let has_textures = textures.is_some();
        if let Some(textures) = textures {
            self.images.textures = textures;
        }
        let has_grown = [
            self.uniform.write(gpu, &[scene.uniform]),
            self.items.write(gpu, &scene.items),
            self.materials.write(gpu, &scene.materials),
            self.settings.write(gpu, &scene.settings),
            self.lights.write(gpu, &scene.lights),
            self.joints.write(gpu, &scene.joints),
        ];
        if has_textures || has_grown.contains(&true) {
            self.bindings = bind(
                gpu,
                [
                    &self.uniform,
                    &self.items,
                    &self.materials,
                    &self.settings,
                    &self.lights,
                    &self.joints,
                ],
                &self.images,
            );
        }
    }
}

fn bind(
    gpu: &Gpu,
    [uniform, items, materials, settings, lights, joints]: [&GrowingBuffer; 6],
    images: &FrameImages,
) -> Bindings {
    Bindings::new(
        &gpu.device,
        "frame",
        wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
        &[
            Slot::Uniform(&uniform.buffer),
            Slot::Storage(&items.buffer),
            Slot::Storage(&materials.buffer),
            Slot::Storage(&settings.buffer),
            Slot::Storage(&lights.buffer),
            Slot::Storage(&joints.buffer),
            Slot::TextureArray(&images.field_layers),
            Slot::Sampler(&images.sampler),
            Slot::TextureArray(&images.textures),
            Slot::Sampler(&images.repeat_sampler),
        ],
    )
}

fn sampler(gpu: &Gpu, edges: wgpu::AddressMode) -> wgpu::Sampler {
    gpu.device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("linear"),
        address_mode_u: edges,
        address_mode_v: edges,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    })
}
