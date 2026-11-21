//! Per-object uniform blocks, one dynamic-offset slot each.

use wgpu::{BindGroup, Buffer, BufferUsages, Device};

use crate::gpu_mesh::GpuMesh;
use crate::instances::Draw;
use std::collections::HashMap;
use std::time::Instant;

use crate::halo_light::Halo;
use crate::mesh::{DrawObject, MeshKey, OBJECT_SIZE, highlight_table, object_bytes, set_halo};
use crate::perf::ShrinkGuard;
use crate::pipelines::Pipelines;
use crate::viewport::PLANET_MESH;

/// The object blocks of one frame in a single buffer; grows on demand.
pub(crate) struct ObjectSlots {
    pub buffer: Buffer,
    pub bind_group: BindGroup,
    pub capacity: usize,
    shrink: ShrinkGuard,
}

/// Fewest slots the buffer keeps.
const MIN_SLOTS: usize = 16;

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
            shrink: ShrinkGuard::default(),
        }
    }

    /// GPU memory held, in bytes.
    pub fn bytes(&self) -> u64 {
        self.buffer.size()
    }

    /// Grows to hold `count` slots of `stride` bytes (a no-op if it already does), and gives
    /// the memory back after a long time with far fewer objects than it was grown for.
    pub fn ensure(&mut self, device: &Device, pipelines: &Pipelines, stride: u64, count: usize) {
        let shrunk = self.shrink.check(
            Instant::now(),
            self.capacity as u64,
            count as u64,
            MIN_SLOTS as u64,
        );
        if count > self.capacity || shrunk.is_some() {
            let capacity = shrunk.map_or_else(
                || count.next_power_of_two(),
                |s| usize::try_from(s).expect("slot count fits usize"),
            );
            let mut next = Self::new(device, pipelines, stride, capacity);
            std::mem::swap(&mut next.shrink, &mut self.shrink);
            *self = next;
        }
    }
}

/// The object blocks of a frame, `stride` bytes apart: first the `drawable` objects, then one per
/// instanced draw (identity transform, the draw's material). Also returns the table of
/// per-face materials that the blocks index into. `halos` holds, for each `drawable` object, its
/// light and the bodies that shade its halo (see `halo_light.rs`).
pub(crate) fn blocks(
    drawable: &[(&DrawObject, &GpuMesh)],
    instanced: &[(&Draw, &GpuMesh)],
    (eye, halos): (glam::DVec3, &[Halo]),
    stride: usize,
) -> (Vec<u8>, Vec<u32>) {
    let mut block = vec![0u8; stride * (drawable.len() + instanced.len())];
    let mut face_table: Vec<u32> = Vec::new();
    let mut write = |i: usize, object: &DrawObject, open: bool| {
        let faces = object.face_materials.as_deref().unwrap_or(&[]);
        let offset = u32::try_from(face_table.len()).expect("face table fits u32");
        face_table.extend_from_slice(faces);
        let len = u32::try_from(faces.len()).expect("face table fits u32");
        let words = highlight_table(&object.faces, &object.mirror_faces);
        let highlight = (!words.is_empty()).then(|| {
            let at = u32::try_from(face_table.len()).expect("face table fits u32");
            face_table.extend_from_slice(&words);
            at
        });
        let mut bytes = object_bytes(object, eye, open, (offset, len), highlight);
        set_halo(&mut bytes, &halos.get(i).copied().unwrap_or_default());
        block[i * stride..i * stride + bytes.len()].copy_from_slice(&bytes);
    };
    for (i, (object, mesh)) in drawable.iter().enumerate() {
        write(i, object, !mesh.closed);
    }
    for (k, (draw, mesh)) in instanced.iter().enumerate() {
        let object = DrawObject {
            material: draw.material,
            face_materials: draw.face_materials.clone(),
            id: draw.id,
            ..DrawObject::new(draw.mesh, glam::DMat4::IDENTITY)
        };
        write(drawable.len() + k, &object, !mesh.closed);
    }
    (block, face_table)
}

/// The objects that can be drawn, with their mesh: planets and stars use the unit sphere, and an
/// object whose mesh was not uploaded is left out.
pub(crate) fn drawable<'a>(
    objects: &'a [DrawObject],
    meshes: &'a HashMap<MeshKey, GpuMesh>,
) -> Vec<(&'a DrawObject, &'a GpuMesh)> {
    objects
        .iter()
        .filter_map(|o| {
            let key = if o.planet.is_some() || o.star.is_some() {
                PLANET_MESH
            } else {
                o.mesh
            };
            meshes.get(&key).map(|m| (o, m))
        })
        .collect()
}

/// The mesh and box proxy of every instanced draw, in draw order.
pub(crate) fn instanced<'a>(
    draws: &'a [Draw],
    meshes: &'a HashMap<MeshKey, GpuMesh>,
) -> Vec<(&'a Draw, &'a GpuMesh)> {
    draws
        .iter()
        .filter_map(|d| {
            let mesh = meshes.get(&d.mesh)?;
            let mesh = if d.proxy {
                mesh.proxy.as_deref()?
            } else {
                mesh
            };
            Some((d, mesh))
        })
        .collect()
}
