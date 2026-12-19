//! Draws without a window, for tests, screenshots and measurements.

use std::sync::Arc;
use std::time::{Duration, Instant};

use bevy::asset::{AssetLoadError, LoadState};
use bevy::camera::{ManualTextureViewHandle, RenderTarget};
use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use bevy::render::texture::{ManualTextureView, ManualTextureViews};
use bevy::time::TimeUpdateStrategy;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use image::RgbaImage;

use crate::plugin::{Drawn, GlyphRenderer, RenderFailure, ShownMoment};
use crate::render::{Gpu, GpuError, read};
use crate::scene::GlyphCamera;
use crate::{GlyphCounts, GlyphGpu, GlyphPlugin, RenderError};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const OUTPUT: ManualTextureViewHandle = ManualTextureViewHandle(0);
const LONGEST_LOAD: Duration = Duration::from_secs(30);

/// An app that runs as fast as it is told to and draws into memory.
pub struct Offscreen {
    pub app: App,
    gpu: Gpu,
    output: wgpu::Texture,
    size: [u32; 2],
}

#[derive(Debug, thiserror::Error)]
pub enum OffscreenError {
    #[error(transparent)]
    Gpu(#[from] GpuError),
    #[error(transparent)]
    Render(#[from] RenderError),
    #[error(transparent)]
    Model(#[from] Arc<AssetLoadError>),
    #[error("the models took longer than {LONGEST_LOAD:?} to load")]
    TooSlow,
    #[error("the graphics card was lost")]
    Lost,
}

/// How long frames took, in milliseconds.
#[derive(Clone, Debug)]
pub struct Timing {
    /// From one frame to the next, with the CPU and GPU both busy.
    pub frame: f32,
    /// The CPU's share.
    pub cpu: f32,
    /// What the GPU spent on each part of a frame.
    pub gpu: Vec<(&'static str, f32)>,
    pub counts: GlyphCounts,
}

impl Offscreen {
    /// `start` adds the game to the app. Files are looked for in `assets`.
    pub fn new(
        size: [u32; 2],
        assets: &str,
        start: impl FnOnce(&mut App),
    ) -> Result<Self, OffscreenError> {
        let glyph_gpu = GlyphGpu::request()?;
        let gpu = glyph_gpu.gpu();
        let output = output_texture(&gpu, size);
        let mut app = App::new();
        app.add_plugins(plugins(&glyph_gpu, assets))
            .add_plugins(GlyphPlugin::new(&glyph_gpu)?)
            .insert_resource(output_view(&output, size))
            .register_required_components_with::<GlyphCamera, RenderTarget>(|| {
                RenderTarget::TextureView(OUTPUT)
            });
        start(&mut app);
        app.finish();
        app.cleanup();
        // Bevy takes no time to have passed before the first time it is told.
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .update_with_duration(Duration::ZERO);
        Ok(Self {
            app,
            gpu,
            output,
            size,
        })
    }

    /// Plays for a while. Every update is drawn, because simulations on the graphics
    /// card only advance when a frame is.
    pub fn play(&mut self, seconds: f32) -> Result<(), OffscreenError> {
        let updates = (seconds / self.tick().as_secs_f32()).round() as u32;
        (0..updates).try_for_each(|_| self.update())
    }

    /// Runs one fixed update and draws what came of it.
    pub fn update(&mut self) -> Result<(), OffscreenError> {
        self.frame(self.tick(), 1.0)
    }

    /// Draws a moment `between` the last two fixed updates, 0 to 1.
    pub fn draw(&mut self, between: f32) -> Result<(), OffscreenError> {
        self.frame(Duration::ZERO, between)
    }

    /// Waits until every model has its parts.
    pub fn finish_loading(&mut self) -> Result<(), OffscreenError> {
        let start = Instant::now();
        // The game may only add its models in the first frame.
        self.draw(1.0)?;
        while self.is_loading()? {
            if start.elapsed() > LONGEST_LOAD {
                return Err(OffscreenError::TooSlow);
            }
            self.draw(1.0)?;
        }
        self.draw(1.0)
    }

    /// The last frame drawn.
    pub fn picture(&self) -> Result<RgbaImage, OffscreenError> {
        let [width, height] = self.size;
        // Rows in a buffer start at multiples of this.
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = readable_buffer(&self.gpu, u64::from(row) * u64::from(height));
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        let target = wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        };
        let source = self.output.as_image_copy();
        encoder.copy_texture_to_buffer(source, target, self.output.size());
        self.gpu.queue.submit([encoder.finish()]);
        let bytes = read(&self.gpu, &buffer).ok_or(OffscreenError::Lost)?;
        let rows = bytes.chunks(row as usize);
        let pixels = rows.flat_map(|padded| &padded[..width as usize * 4]);
        RgbaImage::from_raw(width, height, pixels.copied().collect())
            .ok_or(OffscreenError::Lost)
    }

    /// Draws `frames` frames as fast as possible and reports how long they took.
    pub fn measure(&mut self, frames: u32) -> Result<Timing, OffscreenError> {
        self.renderer_mut()?.renderer.timer.is_on = false;
        self.draw(1.0)?;
        self.wait()?;
        let start = Instant::now();
        let cpu = (0..frames)
            .map(|frame| self.measured_frame(frame))
            .sum::<Result<Duration, _>>()?;
        self.wait()?;
        let milliseconds = |time: Duration| time.as_secs_f32() * 1000.0 / frames as f32;
        let frame = milliseconds(start.elapsed());
        self.renderer_mut()?.renderer.timer.is_on = true;
        self.draw(1.0)?;
        Ok(Timing {
            frame,
            cpu: milliseconds(cpu),
            gpu: self.renderer()?.renderer.timer.read(&self.gpu),
            counts: self.counts()?,
        })
    }

    /// How many glyphs the last frame had.
    pub fn counts(&self) -> Result<GlyphCounts, OffscreenError> {
        let size = size_of::<GlyphCounts>() as u64;
        let buffer = readable_buffer(&self.gpu, size);
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        let tally = &self.renderer()?.renderer.glyphs.tally;
        encoder.copy_buffer_to_buffer(tally, 0, &buffer, 0, size);
        self.gpu.queue.submit([encoder.finish()]);
        let bytes = read(&self.gpu, &buffer).ok_or(OffscreenError::Lost)?;
        Ok(bytemuck::pod_read_unaligned(&bytes))
    }

    /// Gives the time that the CPU was busy.
    fn measured_frame(&mut self, number: u32) -> Result<Duration, OffscreenError> {
        let began = Instant::now();
        // Four frames to an update, as at 240 frames a second.
        let passed = match number % 4 {
            0 => self.tick(),
            _ => Duration::ZERO,
        };
        self.frame(passed, (number % 4) as f32 / 4.0)?;
        let busy = began.elapsed();
        // A window keeps at most two frames waiting, so this does too.
        if number % 2 == 1 {
            self.wait()?;
        }
        Ok(busy)
    }

    fn frame(&mut self, passed: Duration, between: f32) -> Result<(), OffscreenError> {
        self.app
            .insert_resource(TimeUpdateStrategy::ManualDuration(passed))
            .insert_resource(ShownMoment::Between(between));
        self.app.update();
        let failure = self.app.world().resource::<RenderFailure>().take();
        failure.map_or(Ok(()), |error| Err(error.into()))
    }

    fn tick(&self) -> Duration {
        self.app.world().resource::<Time<Fixed>>().timestep()
    }

    /// Gives the first error among the models and levels that have no parts yet.
    fn is_loading(&mut self) -> Result<bool, OffscreenError> {
        let world = self.app.world_mut();
        let mut waiting = world.query_filtered::<Drawn, Without<Children>>();
        let server = world.resource::<AssetServer>();
        let states = waiting
            .iter(world)
            .filter_map(|drawn| Some(server.load_state(drawn.file()?)));
        let checked = states.map(|state| match state {
            LoadState::Failed(error) => Err(error),
            _ => Ok(()),
        });
        let waiting = checked.collect::<Result<Vec<()>, _>>()?;
        Ok(!waiting.is_empty())
    }

    fn renderer(&self) -> Result<&GlyphRenderer, OffscreenError> {
        let render_app = self.app.get_sub_app(RenderApp);
        let renderer = render_app.and_then(|app| app.world().get_resource());
        renderer.ok_or(OffscreenError::Lost)
    }

    fn renderer_mut(&mut self) -> Result<Mut<'_, GlyphRenderer>, OffscreenError> {
        let render_app = self.app.get_sub_app_mut(RenderApp);
        let renderer = render_app.and_then(|app| app.world_mut().get_resource_mut());
        renderer.ok_or(OffscreenError::Lost)
    }

    fn wait(&self) -> Result<(), OffscreenError> {
        let wait = wgpu::PollType::wait_indefinitely();
        let polled = self.gpu.device.poll(wait);
        polled.map(|_| ()).map_err(|_| OffscreenError::Lost)
    }
}

/// Bevy's own, without a window and with the renderer on the main thread.
fn plugins(gpu: &GlyphGpu, assets: &str) -> bevy::app::PluginGroupBuilder {
    DefaultPlugins
        .build()
        .disable::<LogPlugin>()
        .disable::<WinitPlugin>()
        .disable::<PipelinedRenderingPlugin>()
        .set(gpu.render_plugin())
        .set(AssetPlugin {
            file_path: assets.to_owned(),
            ..default()
        })
        .set(WindowPlugin {
            primary_window: None,
            exit_condition: ExitCondition::DontExit,
            ..default()
        })
}

fn output_view(output: &wgpu::Texture, size: [u32; 2]) -> ManualTextureViews {
    let view = ManualTextureView {
        texture_view: output.create_view(&Default::default()).into(),
        size: size.into(),
        view_format: FORMAT,
    };
    let mut views = ManualTextureViews::default();
    views.insert(OUTPUT, view);
    views
}

fn output_texture(gpu: &Gpu, [width, height]: [u32; 2]) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("output"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn readable_buffer(gpu: &Gpu, size: u64) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
