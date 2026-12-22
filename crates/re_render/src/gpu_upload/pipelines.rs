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
        usage,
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
