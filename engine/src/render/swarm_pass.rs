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
use crate::scene::{Root, StoredSwarm, SwarmId, World};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RootRecord {
    position: Vec3,
    colour: [u8; 4],
    normal: Vec3,
    padding: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SwarmRecord {
    count: u32,
    settings: u32,
    size: u32,
    seed: u32,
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
        self.swarms
            .retain(|id, _| world.swarms.iter().any(|(other, _)| other == *id));
        for (id, swarm) in world.swarms.iter() {
            let uploaded = self
                .swarms
                .entry(id)
                .or_insert_with(|| UploadedSwarm::new(gpu, swarm));
            let record = SwarmRecord {
                count: uploaded.count,
                settings: scene.settings.len() as u32,
                size: scene.camera.glyph_size(swarm.size, &scene.view).index() as u32,
                seed: 0,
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
    fn new(gpu: &Gpu, swarm: &StoredSwarm) -> Self {
        use wgpu::BufferUsages as Usage;
        let records: Vec<RootRecord> = swarm.roots.iter().map(root_record).collect();
        let mut roots = GrowingBuffer::new(gpu, "roots", Usage::STORAGE);
        roots.write(gpu, &records);
        let record = GrowingBuffer::new(gpu, "swarm", Usage::UNIFORM);
        let bindings = Bindings::compute(
            &gpu.device,
            "swarm",
            &[Slot::Storage(&roots.buffer), Slot::Uniform(&record.buffer)],
        );
        Self {
            shader: swarm.shader,
            count: records.len() as u32,
            record,
            bindings,
        }
    }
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

fn root_record(root: &Root) -> RootRecord {
    let colour = (root.colour.clamp(Vec3::ZERO, Vec3::ONE) * 255.0).round();
    RootRecord {
        position: root.position,
        colour: [colour.x as u8, colour.y as u8, colour.z as u8, 255],
        normal: root.normal,
        padding: 0,
    }
}
