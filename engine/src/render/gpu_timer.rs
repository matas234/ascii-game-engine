use super::gpu::Gpu;

/// Measures how long the graphics card spends on each part of a frame. Off unless
/// asked for, and always off on cards that cannot time themselves.
pub(crate) struct GpuTimer {
    queries: Option<Queries>,
    pub is_on: bool,
    labels: Vec<&'static str>,
}

struct Queries {
    set: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    readable: wgpu::Buffer,
    nanoseconds_per_tick: f32,
}

const MOST_MARKS: u32 = 32;
const BYTES: u64 = MOST_MARKS as u64 * 8;

impl GpuTimer {
    pub fn new(gpu: &Gpu) -> Self {
        let needed = wgpu::Features::TIMESTAMP_QUERY
            | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        let can_time = gpu.device.features().contains(needed);
        Self {
            queries: can_time.then(|| Queries::new(gpu)),
            is_on: false,
            labels: Vec::new(),
        }
    }

    pub fn begin(&mut self, encoder: &mut wgpu::CommandEncoder) {
        self.labels.clear();
        self.mark(encoder, "start");
    }

    /// Ends the part called `label`.
    pub fn mark(&mut self, encoder: &mut wgpu::CommandEncoder, label: &'static str) {
        let index = self.labels.len() as u32;
        if let (true, Some(queries)) = (self.is_on, &self.queries) {
            encoder.write_timestamp(&queries.set, index);
            self.labels.push(label);
        }
    }

    pub fn finish(&self, encoder: &mut wgpu::CommandEncoder) {
        let (true, Some(queries)) = (self.is_on, &self.queries) else {
            return;
        };
        let count = self.labels.len() as u32;
        encoder.resolve_query_set(&queries.set, 0..count, &queries.resolved, 0);
        let (from, to) = (&queries.resolved, &queries.readable);
        encoder.copy_buffer_to_buffer(from, 0, to, 0, BYTES);
    }

    /// Milliseconds spent on each part of the last frame. Waits for the frame.
    pub fn read(&self, gpu: &Gpu) -> Vec<(&'static str, f32)> {
        let Some(queries) = &self.queries else {
            return Vec::new();
        };
        let Some(bytes) = super::readback::read(gpu, &queries.readable) else {
            return Vec::new();
        };
        let ticks: Vec<u64> = bytemuck::pod_collect_to_vec(&bytes);
        let milliseconds = |pair: &[u64]| {
            let passed = pair[1].saturating_sub(pair[0]) as f32;
            passed * queries.nanoseconds_per_tick / 1e6
        };
        let parts = ticks.windows(2).map(milliseconds);
        self.labels.iter().skip(1).copied().zip(parts).collect()
    }
}

impl Queries {
    fn new(gpu: &Gpu) -> Self {
        use wgpu::BufferUsages as Usage;
        let buffer = |label, usage| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: BYTES,
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            set: gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("timer"),
                ty: wgpu::QueryType::Timestamp,
                count: MOST_MARKS,
            }),
            resolved: buffer("ticks", Usage::QUERY_RESOLVE | Usage::COPY_SRC),
            readable: buffer("read ticks", Usage::MAP_READ | Usage::COPY_DST),
            nanoseconds_per_tick: gpu.queue.get_timestamp_period(),
        }
    }
}
