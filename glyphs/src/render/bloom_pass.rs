use glam::Vec2;

use super::bindings::{Bindings, Slot};
use super::gpu::Gpu;
use super::growing_buffer::GrowingBuffer;
use super::pipelines::{self, layout};
use super::shader_modules::{ShaderError, ShaderModules};
use super::targets::{PICTURE_FORMAT, Targets};

/// Spreads light from glowing glyphs and puts the picture on the output.
pub(crate) struct BloomPass {
    bright: wgpu::RenderPipeline,
    shrink: wgpu::RenderPipeline,
    grow: wgpu::RenderPipeline,
    show: wgpu::RenderPipeline,
    shared: Shared,
    steps: Vec<Step>,
    show_bindings: Bindings,
}

/// What every draw reads besides its textures.
struct Shared {
    sampler: wgpu::Sampler,
    /// The screen's top left corner in the picture.
    corner: GrowingBuffer,
}

/// One full-screen draw from a texture into another.
struct Step {
    source: Bindings,
    target: wgpu::TextureView,
    kind: StepKind,
}

#[derive(Clone, Copy)]
enum StepKind {
    Bright,
    Shrink,
    Grow,
}

impl BloomPass {
    pub fn new(
        gpu: &Gpu,
        modules: &ShaderModules,
        targets: &Targets,
        output: wgpu::TextureFormat,
    ) -> Result<Self, ShaderError> {
        let device = &gpu.device;
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("bloom"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let corner = GrowingBuffer::new(gpu, "corner", wgpu::BufferUsages::UNIFORM);
        let shared = Shared { sampler, corner };
        let show_bindings = show_bindings(gpu, targets, &shared);
        let module = modules.bloom()?;
        let pipeline_layout = layout(device, &[&show_bindings.layout]);
        let pipeline = |entry, target| {
            pipelines::fullscreen(device, &pipeline_layout, &module, entry, target)
        };
        let adding = wgpu::ColorTargetState {
            blend: Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::REPLACE,
            }),
            ..PICTURE_FORMAT.into()
        };
        Ok(Self {
            bright: pipeline("bright_main", PICTURE_FORMAT.into()),
            shrink: pipeline("shrink_main", PICTURE_FORMAT.into()),
            grow: pipeline("grow_main", adding),
            show: pipeline("show_main", output.into()),
            steps: steps(gpu, targets, &shared),
            show_bindings,
            shared,
        })
    }

    pub fn resize(&mut self, gpu: &Gpu, targets: &Targets) {
        self.steps = steps(gpu, targets, &self.shared);
        self.show_bindings = show_bindings(gpu, targets, &self.shared);
    }

    pub fn set_output(
        &mut self,
        gpu: &Gpu,
        modules: &ShaderModules,
        output: wgpu::TextureFormat,
    ) -> Result<(), ShaderError> {
        let module = modules.bloom()?;
        let pipeline_layout = layout(&gpu.device, &[&self.show_bindings.layout]);
        self.show = pipelines::fullscreen(
            &gpu.device,
            &pipeline_layout,
            &module,
            "show_main",
            output.into(),
        );
        Ok(())
    }

    /// Chooses which part of the picture the screen shows.
    pub fn place_screen(&mut self, gpu: &Gpu, corner: Vec2) {
        self.shared.corner.write(gpu, &[corner]);
    }

    pub fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        output: &wgpu::TextureView,
    ) {
        for step in &self.steps {
            let (pipeline, load) = match step.kind {
                StepKind::Bright => (&self.bright, CLEAR),
                StepKind::Shrink => (&self.shrink, CLEAR),
                StepKind::Grow => (&self.grow, wgpu::LoadOp::Load),
            };
            draw(encoder, &step.target, load, pipeline, &step.source);
        }
        draw(encoder, output, CLEAR, &self.show, &self.show_bindings);
    }
}

const CLEAR: wgpu::LoadOp<wgpu::Color> = wgpu::LoadOp::Clear(wgpu::Color::BLACK);

/// Halves the picture again and again, then adds each size back onto the next
/// larger one.
fn steps(gpu: &Gpu, targets: &Targets, shared: &Shared) -> Vec<Step> {
    let levels = &targets.bloom;
    let step = |source: &wgpu::TextureView, target: &wgpu::TextureView, kind| Step {
        source: bind(gpu, source, &targets.picture, shared),
        target: target.clone(),
        kind,
    };
    let bright = levels
        .first()
        .map(|first| step(&targets.picture, first, StepKind::Bright));
    let shrink = levels
        .windows(2)
        .map(|pair| step(&pair[0], &pair[1], StepKind::Shrink));
    let grow = levels
        .windows(2)
        .rev()
        .map(|pair| step(&pair[1], &pair[0], StepKind::Grow));
    bright.into_iter().chain(shrink).chain(grow).collect()
}

fn show_bindings(gpu: &Gpu, targets: &Targets, shared: &Shared) -> Bindings {
    let bloom = targets.bloom.first().unwrap_or(&targets.picture);
    bind(gpu, &targets.picture, bloom, shared)
}

/// `other` must not be the target, even though only the last draw reads it.
fn bind(
    gpu: &Gpu,
    source: &wgpu::TextureView,
    other: &wgpu::TextureView,
    shared: &Shared,
) -> Bindings {
    Bindings::new(
        &gpu.device,
        "bloom",
        wgpu::ShaderStages::FRAGMENT,
        &[
            Slot::Texture(source),
            Slot::Texture(other),
            Slot::Sampler(&shared.sampler),
            Slot::Uniform(&shared.corner.buffer),
        ],
    )
}

fn draw(
    encoder: &mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
    pipeline: &wgpu::RenderPipeline,
    bindings: &Bindings,
) {
    let attachment = wgpu::RenderPassColorAttachment {
        view: target,
        resolve_target: None,
        ops: wgpu::Operations {
            load,
            store: wgpu::StoreOp::Store,
        },
        depth_slice: None,
    };
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("bloom"),
        color_attachments: &[Some(attachment)],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bindings.group, &[]);
    pass.draw(0..3, 0..1);
}
