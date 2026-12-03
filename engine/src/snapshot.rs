use std::path::Path;
use std::time::{Duration, Instant};

use image::RgbaImage;

use crate::scene::Scene;
use crate::texture_renderer::TextureRenderer;
use crate::{Game, Input};

const BYTES_PER_PIXEL: u32 = 4;
const SIMULATED_FRAME: Duration = Duration::from_micros(16_667);
const WARM_UP_FRAMES: u32 = 5;

/// Renders one frame of `game` without opening a window and saves it as a PNG.
pub fn save_snapshot(
    game: &dyn Game,
    size: [u32; 2],
    path: &Path,
) -> image::ImageResult<()> {
    pollster::block_on(render_snapshot(game, size)).save(path)
}

pub async fn render_snapshot(game: &dyn Game, size: [u32; 2]) -> RgbaImage {
    let mut headless = Headless::new(size).await;
    let mut scene = headless.new_scene();
    game.draw(&mut scene);
    let mut encoder = headless.encode_frame(&scene);
    let readback = Readback::new(&headless.device, size);
    readback.copy_from(&mut encoder, headless.renderer.texture());
    headless.queue.submit(std::iter::once(encoder.finish()));
    readback.read(&headless.device)
}

/// Average time to update, build and fully render one frame offscreen, waiting for
/// the GPU each frame. The game advances 1/60 s per frame.
pub fn measure_frame_time(
    game: &mut dyn Game,
    size: [u32; 2],
    frames: u32,
) -> Duration {
    let mut headless = pollster::block_on(Headless::new(size));
    let mut scene = headless.new_scene();
    let input = Input::default();
    let mut run_frames = |count: u32| {
        let start = Instant::now();
        for _ in 0..count {
            game.update(SIMULATED_FRAME, &input);
            scene.clear();
            game.draw(&mut scene);
            headless.render_and_wait(&scene);
        }
        start.elapsed()
    };
    run_frames(WARM_UP_FRAMES);
    run_frames(frames) / frames.max(1)
}

/// A GPU of its own and a renderer that draws into a texture.
struct Headless {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: TextureRenderer,
}

impl Headless {
    async fn new(size: [u32; 2]) -> Self {
        let (device, queue) = headless_gpu().await;
        Self {
            renderer: TextureRenderer::new(&device, &queue, size),
            device,
            queue,
        }
    }

    fn new_scene(&self) -> Scene {
        self.renderer.new_scene()
    }

    fn encode_frame(&mut self, scene: &Scene) -> wgpu::CommandEncoder {
        self.renderer.encode(&self.device, &self.queue, scene)
    }

    fn render_and_wait(&mut self, scene: &Scene) {
        self.renderer.render(&self.device, &self.queue, scene);
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("GPU finished the frame");
    }
}

async fn headless_gpu() -> (wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::default();
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions::default())
        .await
        .expect("no suitable GPU adapter found");
    adapter
        .request_device(&wgpu::DeviceDescriptor::default())
        .await
        .expect("failed to create device")
}

/// A buffer the GPU copies the frame into. Rows are padded to the copy alignment.
struct Readback {
    buffer: wgpu::Buffer,
    size: [u32; 2],
    padded_row_bytes: u32,
}

impl Readback {
    fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        let row_bytes = size[0] * BYTES_PER_PIXEL;
        let padded_row_bytes =
            row_bytes.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("snapshot readback"),
            size: u64::from(padded_row_bytes * size[1]),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            buffer,
            size,
            padded_row_bytes,
        }
    }

    fn copy_from(&self, encoder: &mut wgpu::CommandEncoder, texture: &wgpu::Texture) {
        let [width, height] = self.size;
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_row_bytes),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    fn read(&self, device: &wgpu::Device) -> RgbaImage {
        let slice = self.buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |result| {
            result.expect("failed to map snapshot buffer");
        });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("GPU did not finish the snapshot");
        let mapped = slice.get_mapped_range().expect("snapshot buffer is mapped");
        let [width, height] = self.size;
        let row_bytes = (width * BYTES_PER_PIXEL) as usize;
        let pixels = mapped
            .chunks(self.padded_row_bytes as usize)
            .flat_map(|row| &row[..row_bytes])
            .copied()
            .collect();
        RgbaImage::from_raw(width, height, pixels).expect("pixel count matches size")
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::{Vec3, Vec4};

    use super::*;
    use crate::Glyph;

    const SIZE: [u32; 2] = [64, 64];

    /// A white block at the origin under a square occluder at `height`.
    struct Covered {
        height: f32,
    }

    impl Game for Covered {
        fn update(&mut self, _step: Duration, _input: &Input) {}

        fn draw(&self, scene: &mut Scene) {
            scene.push(Glyph::new('█', Vec3::ZERO, Vec4::ONE));
            let corner = |x: f32, y: f32| Vec3::new(x, y, self.height);
            let square = [
                [corner(-2.0, -2.0), corner(2.0, -2.0), corner(2.0, 2.0)],
                [corner(-2.0, -2.0), corner(2.0, 2.0), corner(-2.0, 2.0)],
            ];
            scene.set_still_occluders(Arc::from(square));
        }
    }

    fn middle_is_lit(height: f32) -> bool {
        let image = pollster::block_on(render_snapshot(&Covered { height }, SIZE));
        image.get_pixel(SIZE[0] / 2, SIZE[1] / 2).0[0] > 128
    }

    #[test]
    fn an_occluder_hides_the_glyph_behind_it_but_is_not_drawn() {
        assert!(!middle_is_lit(2.0));
        let image = pollster::block_on(render_snapshot(&Covered { height: 2.0 }, SIZE));
        assert!(image.pixels().all(|pixel| pixel.0[..3] == [0, 0, 0]));
    }

    #[test]
    fn a_glyph_just_behind_its_own_surface_still_shows() {
        assert!(middle_is_lit(0.1));
        assert!(middle_is_lit(-1.0));
    }
}
