//! GPU instancing with level of detail (P3.7): many copies of a few meshes, one draw call per
//! level of detail.
//!
//! Every frame the CPU walks the instances of a batch, drops those outside the view frustum,
//! measures how many pixels the rest covers and puts each in a level of detail: the caller's meshes
//! from the most to the least detailed, then the bounding box of the first mesh, then nothing
//! (too small to matter). Instances of one level are packed contiguously into one vertex
//! buffer (camera-relative, 48 bytes each) and drawn with one instanced call.

use std::collections::HashMap;
use std::sync::Arc;

use glam::{DVec3, Mat3, Quat, Vec3};
use wgpu::{Buffer, BufferUsages, Device, Queue, VertexAttribute, VertexBufferLayout};
use wgpu::{VertexFormat, VertexStepMode};

use crate::cull::View;
use crate::gpu_mesh::GpuMesh;
use crate::mesh::MeshKey;

/// Bytes per instance on the GPU: three `vec4` rows of the camera-relative model matrix.
pub(crate) const INSTANCE_STRIDE: u64 = 48;

/// Per-instance vertex layout matching `vs_instanced` in `shaders/mesh_lit.wgsl`.
pub(crate) const INSTANCE_LAYOUT: VertexBufferLayout<'static> = VertexBufferLayout {
    array_stride: INSTANCE_STRIDE,
    step_mode: VertexStepMode::Instance,
    attributes: &[
        VertexAttribute {
            format: VertexFormat::Float32x4,
            offset: 0,
            shader_location: 5,
        },
        VertexAttribute {
            format: VertexFormat::Float32x4,
            offset: 16,
            shader_location: 6,
        },
        VertexAttribute {
            format: VertexFormat::Float32x4,
            offset: 32,
            shader_location: 7,
        },
    ],
};

/// Placement of one copy of a mesh: translation (f64, like every world position), rotation and
/// non-uniform scale, applied to the mesh in this order (scale first).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instance {
    /// World position of the mesh origin.
    pub position: DVec3,
    /// Orientation.
    pub rotation: Quat,
    /// Scale along the mesh's local axes.
    pub scale: Vec3,
}

/// One level of detail of a batch.
#[derive(Debug, Clone, PartialEq)]
pub struct LodLevel {
    /// Uploaded mesh to draw at this level.
    pub mesh: MeshKey,
    /// Palette index of the whole mesh (see [`DrawObject::material`](crate::DrawObject)).
    pub material: u32,
    /// Per-face palette indices, as for [`DrawObject::face_materials`](crate::DrawObject).
    pub face_materials: Option<Arc<[u32]>>,
    /// This level is used for instances covering at least this many pixels.
    pub min_pixels: f32,
}

/// A group of instances sharing the same levels of detail.
#[derive(Debug, Clone, PartialEq)]
pub struct InstanceBatch {
    /// Levels of detail, most detailed first, `min_pixels` decreasing. The first mesh's bounds
    /// serve for culling, so it must contain the others. Levels whose mesh is not uploaded are
    /// skipped.
    pub levels: Vec<LodLevel>,
    /// Instances smaller than the last level but at least this many pixels draw as the bounding
    /// box of the first mesh (with the first level's material); smaller ones are not drawn.
    pub box_pixels: f32,
    /// The copies to draw.
    pub instances: Arc<[Instance]>,
}

/// What a frame did with a batch's instances (summed over the batches of the frame).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstanceStats {
    /// Instances considered.
    pub total: usize,
    /// Outside the view frustum.
    pub culled: usize,
    /// Visible but under the size threshold, so not drawn.
    pub too_small: usize,
    /// Instances drawn at each level of detail, in level order, the bounding box last.
    pub per_level: Vec<usize>,
    /// Triangles submitted for the instances.
    pub triangles: u64,
}

impl InstanceStats {
    /// Instances actually drawn.
    pub fn drawn(&self) -> usize {
        self.per_level.iter().sum()
    }
}

/// One instanced draw call, prepared on the CPU.
pub(crate) struct Draw {
    pub mesh: MeshKey,
    /// Draw the mesh's bounding box instead of the mesh.
    pub proxy: bool,
    pub material: u32,
    pub face_materials: Option<Arc<[u32]>>,
    /// First instance in the packed buffer, and how many.
    pub first: u32,
    pub count: u32,
}

pub(crate) struct Prepared {
    /// Packed instance data of every draw, see [`INSTANCE_STRIDE`].
    pub bytes: Vec<u8>,
    pub draws: Vec<Draw>,
    pub stats: InstanceStats,
}

/// Culls and sorts the instances of `batches` into draws.
pub(crate) fn prepare(
    batches: &[InstanceBatch],
    meshes: &HashMap<MeshKey, GpuMesh>,
    view: &View,
) -> Prepared {
    let mut out = Prepared {
        bytes: Vec::new(),
        draws: Vec::new(),
        stats: InstanceStats::default(),
    };
    for batch in batches {
        let levels: Vec<(&LodLevel, &GpuMesh)> = batch
            .levels
            .iter()
            .filter_map(|l| meshes.get(&l.mesh).map(|m| (l, m)))
            .collect();
        out.stats.total += batch.instances.len();
        let Some(&(first_level, first)) = levels.first() else {
            continue;
        };
        let (local_centre, local_radius) = first.sphere();
        // One bucket per level, plus the bounding box.
        let mut buckets: Vec<Vec<u8>> = vec![Vec::new(); levels.len() + 1];
        let boxes = first.proxy.is_some();
        for instance in batch.instances.iter() {
            let linear = Mat3::from_quat(instance.rotation);
            let centre = instance.position + (linear * (local_centre * instance.scale)).as_dvec3();
            let radius = f64::from(local_radius * instance.scale.abs().max_element());
            let Some(pixels) = view.pixel_size(centre, radius) else {
                out.stats.culled += 1;
                continue;
            };
            let pixels = pixels as f32;
            let level = levels.iter().position(|(l, _)| pixels >= l.min_pixels);
            let bucket = match level {
                Some(i) => i,
                None if boxes && pixels >= batch.box_pixels => levels.len(),
                None => {
                    out.stats.too_small += 1;
                    continue;
                }
            };
            push_instance(&mut buckets[bucket], instance, linear, view);
        }
        for (i, bytes) in buckets.into_iter().enumerate() {
            let count = bytes.len() / INSTANCE_STRIDE as usize;
            while out.stats.per_level.len() <= i {
                out.stats.per_level.push(0);
            }
            out.stats.per_level[i] += count;
            if count == 0 {
                continue;
            }
            let (source, level) = match levels.get(i) {
                Some((l, m)) => (*m, *l),
                None => (first, first_level),
            };
            let proxy = i == levels.len();
            let mesh = if proxy {
                source.proxy.as_deref()
            } else {
                Some(source)
            };
            let Some(mesh) = mesh else { continue };
            out.stats.triangles += u64::from(mesh.index_count / 3) * count as u64;
            out.draws.push(Draw {
                mesh: level.mesh,
                proxy,
                material: level.material,
                // The box has its own faces: per-face materials of the real mesh do not apply.
                face_materials: if proxy {
                    None
                } else {
                    level.face_materials.clone()
                },
                first: u32::try_from(out.bytes.len() / INSTANCE_STRIDE as usize)
                    .expect("instance count fits u32"),
                count: u32::try_from(count).expect("instance count fits u32"),
            });
            out.bytes.extend(bytes);
        }
    }
    out
}

/// Appends the rows of the camera-relative model matrix of `instance`.
fn push_instance(out: &mut Vec<u8>, instance: &Instance, rotation: Mat3, view: &View) {
    let s = instance.scale;
    let (x, y, z) = (
        rotation.x_axis * s.x,
        rotation.y_axis * s.y,
        rotation.z_axis * s.z,
    );
    let t = view.relative(instance.position);
    for row in [
        [x.x, y.x, z.x, t.x],
        [x.y, y.y, z.y, t.y],
        [x.z, y.z, z.z, t.z],
    ] {
        out.extend(row.iter().flat_map(|v| v.to_le_bytes()));
    }
}

/// One growable vertex buffer that holds the packed instances of a frame.
pub(crate) struct InstanceBuffer {
    buffer: Buffer,
    capacity: u64,
}

impl InstanceBuffer {
    pub fn new(device: &Device) -> Self {
        Self {
            buffer: Self::allocate(device, 1 << 16),
            capacity: 1 << 16,
        }
    }

    fn allocate(device: &Device, size: u64) -> Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewport_instances"),
            size,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Replaces the content with `bytes`, growing the buffer if needed.
    pub fn upload(&mut self, device: &Device, queue: &Queue, bytes: &[u8]) {
        let size = bytes.len() as u64;
        if size > self.capacity {
            self.capacity = size.next_power_of_two();
            self.buffer = Self::allocate(device, self.capacity);
        }
        if size > 0 {
            queue.write_buffer(&self.buffer, 0, bytes);
        }
    }

    /// The instances `first..first + count`.
    pub fn slice(&self, first: u32, count: u32) -> wgpu::BufferSlice<'_> {
        let start = u64::from(first) * INSTANCE_STRIDE;
        self.buffer
            .slice(start..start + u64::from(count) * INSTANCE_STRIDE)
    }
}
