//! Per-object uniform blocks, one dynamic-offset slot each.

use wgpu::{BindGroup, Buffer, BufferUsages, Device};

use crate::mesh::OBJECT_SIZE;
use crate::pipelines::Pipelines;

/// The object blocks of one frame in a single buffer; grows on demand.
pub(crate) struct ObjectSlots {
    pub buffer: Buffer,
    pub bind_group: BindGroup,
    pub capacity: usize,
}

impl ObjectSlots {
    /// A buffer of `capacity` slots of `stride` bytes and the bind group that exposes one slot.
    pub fn new(device: &Device, pipelines: &Pipelines, stride: u64, capacity: usize) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewport_objects"),
            size: stride * capacity as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewport_objects_bind"),
            layout: &pipelines.object_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(OBJECT_SIZE),
                }),
            }],
        });
        Self {
            buffer,
            bind_group,
            capacity,
        }
    }
}
