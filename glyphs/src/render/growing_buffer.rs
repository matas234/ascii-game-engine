use bytemuck::Pod;

use super::gpu::Gpu;

/// A buffer rewritten from the CPU, made again when its contents outgrow it.
pub(crate) struct GrowingBuffer {
    pub buffer: wgpu::Buffer,
    label: &'static str,
    usage: wgpu::BufferUsages,
}

// Some bindings may not be empty, so a buffer always has room for something.
const SMALLEST_BYTES: u64 = 256;

impl GrowingBuffer {
    pub fn new(gpu: &Gpu, label: &'static str, usage: wgpu::BufferUsages) -> Self {
        let usage = usage | wgpu::BufferUsages::COPY_DST;
        Self {
            buffer: create(gpu, label, usage, SMALLEST_BYTES),
            label,
            usage,
        }
    }

    /// Replaces the contents. Returns whether the buffer was made again, so that
    /// bind groups which use it must be too.
    pub fn write<T: Pod>(&mut self, gpu: &Gpu, contents: &[T]) -> bool {
        let bytes: &[u8] = bytemuck::cast_slice(contents);
        let needed = bytes.len() as u64;
        let must_grow = needed > self.buffer.size();
        if must_grow {
            let size = needed.next_power_of_two();
            self.buffer = create(gpu, self.label, self.usage, size);
        }
        gpu.queue.write_buffer(&self.buffer, 0, bytes);
        must_grow
    }
}

fn create(
    gpu: &Gpu,
    label: &str,
    usage: wgpu::BufferUsages,
    size: u64,
) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage,
        mapped_at_creation: false,
    })
}
