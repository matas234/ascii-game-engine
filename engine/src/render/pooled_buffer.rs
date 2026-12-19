use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::ops::Range;

use bytemuck::Pod;

use super::gpu::Gpu;

/// A buffer with room for many lists that come and go. When it is full, the graphics
/// card copies it into a larger one, so the CPU keeps no copy.
pub(crate) struct PooledBuffer<T> {
    pub buffer: wgpu::Buffer,
    label: &'static str,
    usage: wgpu::BufferUsages,
    room: Room,
    contents: PhantomData<T>,
}

const SMALLEST_LENGTH: u32 = 1024;

impl<T: Pod> PooledBuffer<T> {
    pub fn new(gpu: &Gpu, label: &'static str, usage: wgpu::BufferUsages) -> Self {
        use wgpu::BufferUsages as Usage;
        let usage = usage | Usage::COPY_DST | Usage::COPY_SRC;
        Self {
            buffer: create::<T>(gpu, label, usage, SMALLEST_LENGTH),
            label,
            usage,
            room: Room::new(SMALLEST_LENGTH),
            contents: PhantomData,
        }
    }

    /// Uploads a list and tells where in the buffer it is.
    pub fn add(&mut self, gpu: &Gpu, contents: &[T]) -> Range<u32> {
        let length = contents.len() as u32;
        let place = loop {
            match self.room.take(length) {
                Some(place) => break place,
                None => self.grow(gpu, length),
            }
        };
        let offset = u64::from(place.start) * size_of::<T>() as u64;
        let bytes = bytemuck::cast_slice(contents);
        gpu.queue.write_buffer(&self.buffer, offset, bytes);
        place
    }

    /// Lets new lists take the place of an old one.
    pub fn remove(&mut self, place: Range<u32>) {
        self.room.give_back(place);
    }

    /// Makes room for at least `length` more in one piece.
    fn grow(&mut self, gpu: &Gpu, length: u32) {
        let length = (self.room.length + length).next_power_of_two();
        let larger = create::<T>(gpu, self.label, self.usage, length);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let filled = self.buffer.size();
        encoder.copy_buffer_to_buffer(&self.buffer, 0, &larger, 0, filled);
        gpu.queue.submit([encoder.finish()]);
        self.buffer = larger;
        self.room.grow(length);
    }
}

fn create<T>(
    gpu: &Gpu,
    label: &str,
    usage: wgpu::BufferUsages,
    length: u32,
) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: u64::from(length) * size_of::<T>() as u64,
        usage,
        mapped_at_creation: false,
    })
}

/// Which stretches of a buffer are free.
struct Room {
    length: u32,
    /// The length of each free stretch by its start. No two of them meet.
    free: BTreeMap<u32, u32>,
}

impl Room {
    fn new(length: u32) -> Self {
        Self {
            length,
            free: BTreeMap::from([(0, length)]),
        }
    }

    /// The start of the first free stretch that is long enough.
    fn take(&mut self, length: u32) -> Option<Range<u32>> {
        if length == 0 {
            return Some(0..0);
        }
        let mut stretches = self.free.iter();
        let (&start, &free) = stretches.find(|(_, free)| **free >= length)?;
        self.free.remove(&start);
        if free > length {
            self.free.insert(start + length, free - length);
        }
        Some(start..start + length)
    }

    fn give_back(&mut self, place: Range<u32>) {
        if place.is_empty() {
            return;
        }
        let before = self.free.range(..place.start).next_back();
        let start = match before {
            Some((&start, &length)) if start + length == place.start => start,
            _ => place.start,
        };
        let after = self.free.remove(&place.end).unwrap_or(0);
        self.free.insert(start, place.end + after - start);
    }

    fn grow(&mut self, length: u32) {
        let old = std::mem::replace(&mut self.length, length);
        self.give_back(old..length);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stretches_that_meet_become_one() {
        let mut room = Room::new(30);
        let [a, b, c] =
            [room.take(10), room.take(10), room.take(10)].map(Option::unwrap);
        assert_eq!(room.take(1), None);
        room.give_back(a);
        room.give_back(c);
        assert_eq!(room.take(11), None);
        room.give_back(b);
        assert_eq!(room.take(30), Some(0..30));
    }

    #[test]
    fn growing_adds_to_the_free_end() {
        let mut room = Room::new(16);
        assert_eq!(room.take(10), Some(0..10));
        room.grow(32);
        assert_eq!(room.take(22), Some(10..32));
    }

    #[test]
    fn nothing_takes_no_room() {
        let mut room = Room::new(4);
        assert_eq!(room.take(4), Some(0..4));
        assert_eq!(room.take(0), Some(0..0));
        room.give_back(0..0);
        assert_eq!(room.take(1), None);
    }
}
