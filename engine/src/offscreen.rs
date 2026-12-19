//! Draws without a window, for tests, screenshots and measurements.

use std::time::Instant;

use image::RgbaImage;

use crate::Game;
use crate::app::{Input, StageError, Tick};
use crate::game::update;
use crate::render::{GlyphCounts, Gpu, GpuError, RenderError, Renderer, read};
use crate::scene::World;
use crate::ui::UiState;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const UPDATES_PER_SECOND: f32 = 60.0;

/// A game that runs as fast as it is told to and draws into memory.
pub struct Offscreen<G> {
    pub game: G,
    pub world: World,
    ui: UiState,
    renderer: Renderer,
    output: wgpu::Texture,
    updates: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum OffscreenError {
    #[error(transparent)]
    Render(#[from] RenderError),
    #[error("the game could not start")]
    Start(#[source] StageError),
    #[error("the graphics card was lost")]
    Lost,
}

impl From<GpuError> for OffscreenError {
    fn from(error: GpuError) -> Self {
        Self::Render(error.into())
    }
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

impl<G: Game> Offscreen<G> {
    pub fn new(
        size: [u32; 2],
        start: impl FnOnce(&mut World) -> Result<G, StageError>,
    ) -> Result<Self, OffscreenError> {
        let gpu = Gpu::headless()?;
        let output = output_texture(&gpu, size);
        let renderer = Renderer::new(gpu, FORMAT, size)?;
        let mut world = World::default();
        Ok(Self {
            game: start(&mut world).map_err(OffscreenError::Start)?,
            world,
            ui: UiState::default(),
            renderer,
            output,
            updates: 0,
        })
    }

    /// Plays for a while. Every update is drawn, because simulations on the graphics
    /// card only advance when a frame is.
    pub fn play(&mut self, seconds: f32, input: &Input) -> Result<(), OffscreenError> {
        let updates = (seconds * UPDATES_PER_SECOND).round() as u32;
        (0..updates).try_for_each(|_| {
            self.update(input);
            self.draw(1.0)
        })
    }

    pub fn update(&mut self, input: &Input) {
        let seconds = 1.0 / UPDATES_PER_SECOND;
        let tick = Tick {
            seconds,
            time: self.updates as f32 * seconds,
            number: self.updates,
        };
        self.updates += 1;
        let playing = (&mut self.game, &mut self.world, &mut self.ui);
        update(playing, input, &tick, self.renderer.size());
    }

    /// Draws a moment `between` the last two updates, 0 to 1.
    pub fn draw(&mut self, between: f32) -> Result<(), OffscreenError> {
        let seen = self.renderer.screen_view(&self.world, between);
        self.ui.follow(None, &seen, between);
        let view = self.output.create_view(&Default::default());
        self.renderer
            .render(&mut self.world, &self.ui, between, &view)?;
        Ok(())
    }

    /// The last frame drawn.
    pub fn picture(&self) -> Result<RgbaImage, OffscreenError> {
        let gpu = &self.renderer.gpu;
        let [width, height] = self.renderer.size();
        // Rows in a buffer start at multiples of this.
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = readable_buffer(gpu, u64::from(row) * u64::from(height));
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.output.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            self.output.size(),
        );
        gpu.queue.submit([encoder.finish()]);
        let bytes = read(gpu, &buffer).ok_or(OffscreenError::Lost)?;
        let pixels = bytes
            .chunks(row as usize)
            .flat_map(|padded| &padded[..width as usize * 4])
            .copied()
            .collect();
        RgbaImage::from_raw(width, height, pixels).ok_or(OffscreenError::Lost)
    }

    /// Draws `frames` frames as fast as possible and reports how long they took.
    pub fn measure(
        &mut self,
        frames: u32,
        input: &Input,
    ) -> Result<Timing, OffscreenError> {
        self.renderer.timer.is_on = false;
        self.draw(1.0)?;
        self.wait()?;
        let start = Instant::now();
        let mut cpu = 0.0;
        for frame in 0..frames {
            let began = Instant::now();
            // Four frames to an update, as at 240 frames a second.
            if frame % 4 == 0 {
                self.update(input);
            }
            self.draw((frame % 4) as f32 / 4.0)?;
            cpu += began.elapsed().as_secs_f32();
            // A window keeps at most two frames waiting, so this does too.
            if frame % 2 == 1 {
                self.wait()?;
            }
        }
        self.wait()?;
        let per_frame = 1000.0 / frames as f32;
        let frame = start.elapsed().as_secs_f32() * per_frame;
        self.renderer.timer.is_on = true;
        self.draw(1.0)?;
        Ok(Timing {
            frame,
            cpu: cpu * per_frame,
            gpu: self.renderer.timer.read(&self.renderer.gpu),
            counts: self.counts()?,
        })
    }

    /// How many glyphs the last frame had.
    pub fn counts(&self) -> Result<GlyphCounts, OffscreenError> {
        let gpu = &self.renderer.gpu;
        let size = size_of::<GlyphCounts>() as u64;
        let buffer = readable_buffer(gpu, size);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let tally = &self.renderer.glyphs.tally;
        encoder.copy_buffer_to_buffer(tally, 0, &buffer, 0, size);
        gpu.queue.submit([encoder.finish()]);
        let bytes = read(gpu, &buffer).ok_or(OffscreenError::Lost)?;
        Ok(bytemuck::pod_read_unaligned(&bytes))
    }

    fn wait(&self) -> Result<(), OffscreenError> {
        let wait = wgpu::PollType::wait_indefinitely();
        let polled = self.renderer.gpu.device.poll(wait);
        polled.map(|_| ()).map_err(|_| OffscreenError::Lost)
    }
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
