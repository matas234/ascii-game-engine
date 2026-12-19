use super::gpu::Gpu;

/// Waits for the graphics card and copies out a buffer made with `MAP_READ`. `None`
/// if the card was lost.
pub(crate) fn read(gpu: &Gpu, buffer: &wgpu::Buffer) -> Option<Vec<u8>> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, move |result| {
        // The receiver only goes away if this function already returned.
        let _ = sender.send(result);
    });
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
    receiver.recv().ok()?.ok()?;
    let bytes = slice.get_mapped_range().ok()?.to_vec();
    buffer.unmap();
    Some(bytes)
}
