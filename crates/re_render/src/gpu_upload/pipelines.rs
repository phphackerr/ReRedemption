//! Render pipeline and state creation.

use super::*;

pub(crate) fn create_buffer_init_if_not_empty(
    device: &wgpu::Device,
    label: &str,
    contents: &[u8],
    usage: wgpu::BufferUsages,
) -> Option<wgpu::Buffer> {
    if contents.is_empty() {
        return None;
    }
    Some(
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents,
            usage,
        }),
    )
}

/// What a buffer needs to be written to and moved to a larger one.
const GROWING: wgpu::BufferUsages =
    wgpu::BufferUsages::COPY_DST.union(wgpu::BufferUsages::COPY_SRC);

/// A buffer that holds `contents` and `room` more of the same.
pub(crate) fn create_buffer_with_room<T: bytemuck::Pod>(
    device: &wgpu::Device,
    label: &str,
    contents: &[T],
    room: usize,
    usage: wgpu::BufferUsages,
) -> Option<wgpu::Buffer> {
    if contents.is_empty() {
        return None;
    }
    let filled = std::mem::size_of_val(contents) as u64;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: filled + (room * std::mem::size_of::<T>()) as u64,
        usage: usage | GROWING,
        mapped_at_creation: true,
    });
    buffer
        .slice(..filled)
        .get_mapped_range_mut()
        .expect("a new buffer is mapped")
        .copy_from_slice(bytemuck::cast_slice(contents));
    buffer.unmap();
    Some(buffer)
}

/// Brings `buffer`, made by `create_buffer_with_room`, up to `contents`, which are new from
/// `first` on. What it holds already never leaves the graphics card.
pub(crate) fn add_to_buffer<T: bytemuck::Pod>(
    device: &wgpu::Device,
    queue: &crate::FrameQueue,
    label: &str,
    buffer: &mut Option<wgpu::Buffer>,
    contents: &[T],
    first: usize,
    room: usize,
    usage: wgpu::BufferUsages,
) {
    let Some(held) = buffer else {
        *buffer = create_buffer_with_room(device, label, contents, room, usage);
        return;
    };
    let needed = std::mem::size_of_val(contents) as u64;
    if held.size() < needed {
        let larger = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: needed + (room * std::mem::size_of::<T>()) as u64,
            usage: usage | GROWING,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        let kept = std::mem::size_of_val(&contents[..first]) as u64;
        encoder.copy_buffer_to_buffer(held, 0, &larger, 0, kept);
        queue.submit([encoder.finish()]);
        *held = larger;
    }
    super::write_vertex_range(queue, held, contents, first, contents.len());
}
