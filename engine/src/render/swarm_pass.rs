use std::collections::HashMap;
use std::sync::Arc;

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
use crate::scene::{PackedRoot, StoredSwarm, SwarmId, World};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SwarmRecord {
    count: u32,
    settings: u32,
    size: u32,
    seed: u32,
    place: Vec3,
    padding: u32,
}

/// Places and shades the free glyphs of every swarm.
pub(crate) struct SwarmPass {
    layout: Option<wgpu::PipelineLayout>,
    pipelines: HashMap<Shader, wgpu::ComputePipeline>,
    swarms: HashMap<SwarmId, UploadedSwarm>,
}

struct UploadedSwarm {
    shader: Shader,
    count: u32,
    source: Arc<[PackedRoot]>,
    roots: wgpu::Buffer,
    record: GrowingBuffer,
    bindings: Bindings,
}

const GROUP: u32 = 64;
/// Groups in one row of a dispatch, as `shaders/swarm.wgsl` counts them.
const GROUPS_IN_ROW: u32 = 32768;

impl SwarmPass {
    pub fn new() -> Self {
        Self {
            layout: None,
            pipelines: HashMap::new(),
            swarms: HashMap::new(),
        }
    }

    /// Uploads new swarms, forgets removed ones and appends every swarm's settings
    /// to the frame's.
    pub fn prepare(
        &mut self,
        gpu: &Gpu,
        modules: &ShaderModules,
        frame: &wgpu::BindGroupLayout,
        glyphs: &GlyphMaker,
        world: &World,
        scene: &mut FrameScene,
    ) -> Result<(), ShaderError> {
        self.swarms.retain(|id, _| world.swarms.contains(*id));
        for (id, swarm) in world.swarms.iter() {
            if !self.swarms.contains_key(&id) {
                let roots = self.roots_of(gpu, swarm);
                let uploaded = UploadedSwarm::new(gpu, swarm, roots);
                self.swarms.insert(id, uploaded);
            }
            let Some(uploaded) = self.swarms.get_mut(&id) else {
                continue;
            };
            let record = SwarmRecord {
                count: uploaded.count,
                settings: scene.settings.len() as u32,
                size: scene.camera.glyph_size(swarm.size, &scene.view).index() as u32,
                seed: 0,
                place: swarm.place,
                padding: 0,
            };
            uploaded.record.write(gpu, &[record]);
            scene.settings.extend(&swarm.settings);
            if self.pipelines.contains_key(&swarm.shader) {
                continue;
            }
            let layout = self.layout.get_or_insert_with(|| {
                let making = &glyphs.making.layout;
                let surfaces = &glyphs.surfaces.layout;
                let roots = &uploaded.bindings.layout;
                layout(&gpu.device, &[frame, surfaces, making, roots])
            });
            let pipeline = swarm_pipeline(gpu, modules, layout, swarm)?;
            self.pipelines.insert(swarm.shader, pipeline);
        }
        Ok(())
    }

    /// Copies of a swarm, such as those in copies of a level, share their roots.
    fn roots_of(&self, gpu: &Gpu, swarm: &StoredSwarm) -> wgpu::Buffer {
        let mut uploaded = self.swarms.values();
        match uploaded.find(|other| Arc::ptr_eq(&other.source, &swarm.roots)) {
            Some(copy) => copy.roots.clone(),
            None => upload_roots(gpu, &swarm.roots),
        }
    }

    pub fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
        glyphs: &GlyphMaker,
    ) {
        if self.swarms.is_empty() {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("swarms"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(1, &glyphs.surfaces.group, &[]);
        pass.set_bind_group(2, &glyphs.making.group, &[]);
        for swarm in self.swarms.values() {
            let Some(pipeline) = self.pipelines.get(&swarm.shader) else {
                continue;
            };
            let groups = swarm.count.div_ceil(GROUP);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(3, &swarm.bindings.group, &[]);
            pass.dispatch_workgroups(
                groups.min(GROUPS_IN_ROW),
                groups.div_ceil(GROUPS_IN_ROW),
                1,
            );
        }
    }
}

impl UploadedSwarm {
    fn new(gpu: &Gpu, swarm: &StoredSwarm, roots: wgpu::Buffer) -> Self {
        let record = GrowingBuffer::new(gpu, "swarm", wgpu::BufferUsages::UNIFORM);
        let bindings = Bindings::compute(
            &gpu.device,
            "swarm",
            &[Slot::Storage(&roots), Slot::Uniform(&record.buffer)],
        );
        Self {
            shader: swarm.shader,
            count: swarm.roots.len() as u32,
            source: swarm.roots.clone(),
            roots,
            record,
            bindings,
        }
    }
}

fn upload_roots(gpu: &Gpu, roots: &[PackedRoot]) -> wgpu::Buffer {
    let mut uploaded = GrowingBuffer::new(gpu, "roots", wgpu::BufferUsages::STORAGE);
    uploaded.write(gpu, roots);
    uploaded.buffer
}

fn swarm_pipeline(
    gpu: &Gpu,
    modules: &ShaderModules,
    layout: &wgpu::PipelineLayout,
    swarm: &StoredSwarm,
) -> Result<wgpu::ComputePipeline, ShaderError> {
    let module = modules.swarm(GameShader {
        shader: swarm.shader,
        source: swarm.shader.source,
        settings: &swarm.settings_wgsl,
    })?;
    Ok(pipelines::compute(
        &gpu.device,
        layout,
        &module,
        "shade_swarm",
    ))
}
