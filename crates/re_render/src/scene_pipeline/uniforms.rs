//! Small uniforms that share one GPU buffer.

use super::*;

/// One uniform among those a buffer holds. A buffer of its own for each would cost far more
/// memory than the uniform itself: some drivers hand out no less than 64 KB at a time.
#[derive(Debug, Clone)]
pub(crate) struct UniformSlot {
    buffer: wgpu::Buffer,
    offset: u64,
    size: std::num::NonZeroU64,
}

impl UniformSlot {
    /// A buffer holding all of `uniforms`, as the slots they are in.
    pub(crate) fn many<T: Pod>(device: &wgpu::Device, label: &str, uniforms: &[T]) -> Vec<Self> {
        let Some(size) = std::num::NonZeroU64::new(std::mem::size_of::<T>() as u64) else {
            return Vec::new();
        };
        if uniforms.is_empty() {
            return Vec::new();
        }
        let alignment = u64::from(device.limits().min_uniform_buffer_offset_alignment).max(16);
        let stride = size.get().next_multiple_of(alignment);
        let mut contents = vec![0; stride as usize * uniforms.len()];
        for (slot, uniform) in contents.chunks_exact_mut(stride as usize).zip(uniforms) {
            slot[..size.get() as usize].copy_from_slice(bytemuck::bytes_of(uniform));
        }
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: &contents,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        (0..uniforms.len() as u64)
            .map(|index| Self {
                buffer: buffer.clone(),
                offset: index * stride,
                size,
            })
            .collect()
    }

    pub(crate) fn binding(&self) -> wgpu::BindingResource<'_> {
        wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer: &self.buffer,
            offset: self.offset,
            size: Some(self.size),
        })
    }

    pub(crate) fn write<T: Pod>(&self, queue: &crate::FrameQueue, uniform: &T) {
        debug_assert_eq!(std::mem::size_of::<T>() as u64, self.size.get());
        queue.write_buffer(&self.buffer, self.offset, bytemuck::bytes_of(uniform));
    }
}
