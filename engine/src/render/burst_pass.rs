use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use super::bindings::{Bindings, Slot};
use super::frame_scene::FrameScene;
use super::glyph_maker::GlyphMaker;
use super::gpu::Gpu;
use super::growing_buffer::GrowingBuffer;
use super::pipelines::{self, layout};
use super::shader_modules::{GameShader, ShaderError, ShaderModules};
use crate::material::Shader;
use crate::scene::{BurstId, LiveBurst, StoredBursts, World};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BurstRecord {
    origin: Vec3,
    started: f32,
    velocity: Vec3,
    spread: f32,
    count: u32,
    seed: u32,
    padding: [u32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct KindRecord {
    settings: u32,
    size: u32,
    seconds: f32,
    padding: u32,
}

/// Places and shades the particles of every live burst.
pub(crate) struct BurstPass {
    layout: Option<wgpu::PipelineLayout>,
    pipelines: HashMap<Shader, wgpu::ComputePipeline>,
    kinds: HashMap<BurstId, UploadedKind>,
}

struct UploadedKind {
    shader: Shader,
    /// Groups for the largest burst across, and bursts down.
    groups: [u32; 2],
    bursts: GrowingBuffer,
    record: GrowingBuffer,
    bindings: Bindings,
}

const GROUP: u32 = 64;
/// The most groups along one side of a dispatch that WebGPU promises.
const MOST_GROUPS: u32 = 65535;

impl BurstPass {
    pub fn new() -> Self {
        Self {
            layout: None,
            pipelines: HashMap::new(),
            kinds: HashMap::new(),
        }
    }

    /// Uploads the live bursts and appends every kind's settings to the frame's.
    /// Builds pipelines before the first burst, so that setting one off never stalls.
    pub fn prepare(
        &mut self,
        gpu: &Gpu,
        modules: &ShaderModules,
        frame: &wgpu::BindGroupLayout,
        glyphs: &GlyphMaker,
        world: &World,
        scene: &mut FrameScene,
    ) -> Result<(), ShaderError> {
        self.kinds
            .retain(|id, _| world.bursts.iter().any(|(other, _)| other == *id));
        for (id, kind) in world.bursts.iter() {
            let uploaded = self
                .kinds
                .entry(id)
                .or_insert_with(|| UploadedKind::new(gpu, kind));
            let size = world.camera.glyph_size(kind.size, &scene.view);
            let record = KindRecord {
                settings: scene.settings.len() as u32,
                size: size.index() as u32,
                seconds: kind.seconds,
                padding: 0,
            };
            uploaded.write(gpu, kind, record);
            scene.settings.extend(&kind.settings);
            if self.pipelines.contains_key(&kind.shader) {
                continue;
            }
            let layout = self.layout.get_or_insert_with(|| {
                let making = &glyphs.making.layout;
                let surfaces = &glyphs.surfaces.layout;
                let bursts = &uploaded.bindings.layout;
                layout(&gpu.device, &[frame, surfaces, making, bursts])
            });
            let module = modules.burst(GameShader {
                shader: kind.shader,
                source: kind.shader.source,
                settings: &kind.settings_wgsl,
            })?;
            let pipeline =
                pipelines::compute(&gpu.device, layout, &module, "shade_burst");
            self.pipelines.insert(kind.shader, pipeline);
        }
        Ok(())
    }

    pub fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
        glyphs: &GlyphMaker,
    ) {
        let mut flying = self.kinds.values().filter(|kind| kind.groups[1] > 0);
        let Some(first) = flying.next() else {
            return;
        };
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("bursts"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(1, &glyphs.surfaces.group, &[]);
        pass.set_bind_group(2, &glyphs.making.group, &[]);
        for kind in std::iter::once(first).chain(flying) {
            let Some(pipeline) = self.pipelines.get(&kind.shader) else {
                continue;
            };
            let [across, down] = kind.groups;
            pass.set_pipeline(pipeline);
            pass.set_bind_group(3, &kind.bindings.group, &[]);
            pass.dispatch_workgroups(across, down, 1);
        }
    }
}

impl UploadedKind {
    fn new(gpu: &Gpu, kind: &StoredBursts) -> Self {
        use wgpu::BufferUsages as Usage;
        let bursts = GrowingBuffer::new(gpu, "bursts", Usage::STORAGE);
        let record = GrowingBuffer::new(gpu, "burst kind", Usage::UNIFORM);
        Self {
            shader: kind.shader,
            groups: [0, 0],
            bindings: bind(gpu, &bursts, &record),
            bursts,
            record,
        }
    }

    fn write(&mut self, gpu: &Gpu, kind: &StoredBursts, record: KindRecord) {
        let records: Vec<_> = kind.live.iter().map(burst_record).collect();
        let largest = records.iter().map(|burst| burst.count).max().unwrap_or(0);
        self.groups = [
            largest.div_ceil(GROUP).min(MOST_GROUPS),
            records.len() as u32,
        ];
        let has_moved = self.record.write(gpu, &[record]);
        if self.bursts.write(gpu, &records) || has_moved {
            self.bindings = bind(gpu, &self.bursts, &self.record);
        }
    }
}

fn bind(gpu: &Gpu, bursts: &GrowingBuffer, record: &GrowingBuffer) -> Bindings {
    Bindings::compute(
        &gpu.device,
        "bursts",
        &[Slot::Storage(&bursts.buffer), Slot::Uniform(&record.buffer)],
    )
}

fn burst_record(live: &LiveBurst) -> BurstRecord {
    BurstRecord {
        origin: live.burst.position,
        started: live.started,
        velocity: live.burst.velocity,
        spread: live.burst.spread,
        count: live.burst.count,
        seed: live.seed,
        padding: [0; 2],
    }
}
