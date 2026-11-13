//! Per-object uniform blocks, one dynamic-offset slot each.

use wgpu::{BindGroup, Buffer, BufferUsages, Device};

use crate::gpu_mesh::GpuMesh;
use crate::instances::Draw;
use crate::mesh::{DrawObject, OBJECT_SIZE, object_bytes};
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

    /// Grows to hold `count` slots of `stride` bytes (a no-op if it already does).
    pub fn ensure(&mut self, device: &Device, pipelines: &Pipelines, stride: u64, count: usize) {
        if count > self.capacity {
            *self = Self::new(device, pipelines, stride, count.next_power_of_two());
        }
    }
}

/// The object blocks of a frame, `stride` bytes apart: first the `drawable` objects, then one per
/// instanced draw (identity transform, the draw's material). Also returns the table of
/// per-face materials that the blocks index into.
pub(crate) fn blocks(
    drawable: &[(&DrawObject, &GpuMesh)],
    instanced: &[(&Draw, &GpuMesh)],
    eye: glam::DVec3,
    stride: usize,
) -> (Vec<u8>, Vec<u32>) {
    let mut block = vec![0u8; stride * (drawable.len() + instanced.len())];
    let mut face_table: Vec<u32> = Vec::new();
    let mut write = |i: usize, object: &DrawObject, open: bool| {
        let faces = object.face_materials.as_deref().unwrap_or(&[]);
        let offset = u32::try_from(face_table.len()).expect("face table fits u32");
        face_table.extend_from_slice(faces);
        let len = u32::try_from(faces.len()).expect("face table fits u32");
        let bytes = object_bytes(object, eye, open, (offset, len));
        block[i * stride..i * stride + bytes.len()].copy_from_slice(&bytes);
    };
    for (i, (object, mesh)) in drawable.iter().enumerate() {
        write(i, object, !mesh.closed);
    }
    for (k, (draw, mesh)) in instanced.iter().enumerate() {
        let object = DrawObject {
            material: draw.material,
            face_materials: draw.face_materials.clone(),
            ..DrawObject::new(draw.mesh, glam::DMat4::IDENTITY)
        };
        write(drawable.len() + k, &object, !mesh.closed);
    }
    (block, face_table)
}
