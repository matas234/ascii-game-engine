use bytemuck::{Pod, Zeroable};

use super::bindings::{Bindings, Slot};
use super::gpu::Gpu;
use super::kinds::KindStore;
use super::pipelines::{self, layout};
use super::shader_modules::{ShaderError, ShaderModules};
use super::shadow_pass::ShadowPass;
use super::targets::Targets;

pub(crate) const GLYPH_CAPACITY: u32 = 1 << 21;
/// Room for the glyphs of portraits, after those of the world.
const PORTRAIT_CAPACITY: u32 = 1 << 16;
pub(crate) const ANCHOR_CAPACITY: u32 = 1 << 19;
/// How many kinds of material the shaders count glyphs for.
pub(crate) const MOST_KINDS: u32 = 64;

/// The size of `PlacedGlyph` in `shaders/glyphs.wgsl`.
pub(crate) const PLACED_GLYPH_BYTES: u64 = 24;
/// The size of the arguments of one indexed draw.
pub(crate) const DRAW_BYTES: u64 = 20;
const ANCHOR_BYTES: u64 = 16;
const DISPATCH_BYTES: u64 = 16;
const TALLY_BYTES: u64 = (3 + 3 * MOST_KINDS as u64) * 4;

/// What one frame turned into, for measuring.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct GlyphCounts {
    /// Places on surfaces where a glyph belongs.
    pub anchors: u32,
    /// Glyphs drawn, swarms and outlines included.
    pub glyphs: u32,
    /// Glyphs of portraits in panels.
    pub portrait_glyphs: u32,
}

/// Turns the hidden render into glyphs, on the graphics card from start to end.
pub(crate) struct GlyphMaker {
    pub tally: wgpu::Buffer,
    pub placed: wgpu::Buffer,
    pub text_draws: wgpu::Buffer,
    dispatches: wgpu::Buffer,
    planning: Bindings,
    pub making: Bindings,
    pub surfaces: Bindings,
    find_anchors: wgpu::ComputePipeline,
    plan_kinds: wgpu::ComputePipeline,
    sort_anchors: wgpu::ComputePipeline,
    finish_glyphs: wgpu::ComputePipeline,
    find_outlines: wgpu::ComputePipeline,
}

impl GlyphMaker {
    pub fn new(
        gpu: &Gpu,
        modules: &ShaderModules,
        frame: &wgpu::BindGroupLayout,
        targets: &Targets,
        shadow: &ShadowPass,
    ) -> Result<Self, ShaderError> {
        use wgpu::BufferUsages as Usage;
        let device = &gpu.device;
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | Usage::STORAGE,
                mapped_at_creation: false,
            })
        };
        let tally = buffer("tally", TALLY_BYTES, Usage::COPY_DST | Usage::COPY_SRC);
        let capacity = u64::from(ANCHOR_CAPACITY);
        let anchors = buffer("anchors", capacity * ANCHOR_BYTES, Usage::empty());
        let sorted = buffer("sorted anchors", capacity * 4, Usage::empty());
        let most_placed = u64::from(GLYPH_CAPACITY + PORTRAIT_CAPACITY);
        let placed_bytes = most_placed * PLACED_GLYPH_BYTES;
        let placed = buffer("glyphs", placed_bytes, Usage::empty());
        let dispatch_bytes = (u64::from(MOST_KINDS) + 1) * DISPATCH_BYTES;
        let dispatches = buffer("dispatches", dispatch_bytes, Usage::INDIRECT);
        let text_draws = buffer("text draws", 4 * DRAW_BYTES, Usage::INDIRECT);

        let shared = [&tally, &anchors, &sorted].map(Slot::StorageMut);
        let [a, b, c] = shared;
        let planning_slots = [
            a,
            b,
            c,
            Slot::StorageMut(&dispatches),
            Slot::StorageMut(&text_draws),
        ];
        let planning = Bindings::compute(device, "planning", &planning_slots);
        // A buffer that drives a dispatch cannot be bound, so `making` leaves out
        // `dispatches`.
        let making =
            Bindings::compute(device, "making", &[a, b, c, Slot::StorageMut(&placed)]);
        let surfaces = bind_surfaces(gpu, targets, shadow);
        let groups = [frame, &surfaces.layout, &planning.layout];
        let plan_layout = layout(device, &groups);
        let anchor_module = modules.anchors()?;
        let plan =
            |entry| pipelines::compute(device, &plan_layout, &anchor_module, entry);
        let making_layout = layout(device, &[frame, &surfaces.layout, &making.layout]);
        Ok(Self {
            find_anchors: plan("find_anchors"),
            plan_kinds: plan("plan_kinds"),
            sort_anchors: pipelines::compute(
                device,
                &making_layout,
                &anchor_module,
                "sort_anchors",
            ),
            finish_glyphs: plan("finish_glyphs"),
            find_outlines: pipelines::compute(
                device,
                &making_layout,
                &modules.outlines()?,
                "find_outlines",
            ),
            tally,
            placed,
            text_draws,
            dispatches,
            planning,
            making,
            surfaces,
        })
    }

    pub fn resize(&mut self, gpu: &Gpu, targets: &Targets, shadow: &ShadowPass) {
        self.surfaces = bind_surfaces(gpu, targets, shadow);
    }

    pub fn find_anchors(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
        [width, height]: [u32; 2],
    ) {
        encoder.clear_buffer(&self.tally, 0, None);
        let mut pass = self.begin(encoder, "anchors", frame, &self.planning);
        pass.set_pipeline(&self.find_anchors);
        pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
        pass.set_pipeline(&self.plan_kinds);
        pass.dispatch_workgroups(1, 1, 1);
        drop(pass);
        // A buffer can only drive a dispatch in a pass that does not write it.
        let mut pass = self.begin(encoder, "sort anchors", frame, &self.making);
        pass.set_pipeline(&self.sort_anchors);
        let all_kinds = u64::from(MOST_KINDS) * DISPATCH_BYTES;
        pass.dispatch_workgroups_indirect(&self.dispatches, all_kinds);
    }

    pub fn shade(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
        kinds: &KindStore,
    ) {
        let mut pass = self.begin(encoder, "shade glyphs", frame, &self.making);
        for (number, kind) in kinds.iter() {
            pass.set_pipeline(&kind.glyphs);
            let offset = number as u64 * DISPATCH_BYTES;
            pass.dispatch_workgroups_indirect(&self.dispatches, offset);
        }
    }

    pub fn find_outlines(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
        [width, height]: [u32; 2],
    ) {
        let mut pass = self.begin(encoder, "outlines", frame, &self.making);
        pass.set_pipeline(&self.find_outlines);
        pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
    }

    /// Turns the number of glyphs into draw calls.
    pub fn finish(&self, encoder: &mut wgpu::CommandEncoder, frame: &wgpu::BindGroup) {
        let mut pass = self.begin(encoder, "finish glyphs", frame, &self.planning);
        pass.set_pipeline(&self.finish_glyphs);
        pass.dispatch_workgroups(1, 1, 1);
    }

    fn begin<'a>(
        &self,
        encoder: &'a mut wgpu::CommandEncoder,
        label: &str,
        frame: &wgpu::BindGroup,
        buffers: &Bindings,
    ) -> wgpu::ComputePass<'a> {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some(label),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(1, &self.surfaces.group, &[]);
        pass.set_bind_group(2, &buffers.group, &[]);
        pass
    }
}

fn bind_surfaces(gpu: &Gpu, targets: &Targets, shadow: &ShadowPass) -> Bindings {
    let [item, colour, normal, uv] = &targets.surfaces;
    Bindings::compute(
        &gpu.device,
        "surfaces",
        &[
            Slot::Integers(item),
            Slot::Texture(colour),
            Slot::Texture(normal),
            Slot::Exact(uv),
            Slot::Depth(&targets.depth_only),
            Slot::Depth(&shadow.map),
            Slot::ShadowSampler(&shadow.sampler),
        ],
    )
}
