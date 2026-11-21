//! An uploaded mesh: GPU buffers, bounds, and the box that stands in for it at a distance.

use glam::Vec3;
use space3d_mesh::{FlatMesh, primitives};
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{Buffer, BufferUsages, Device};

use crate::mesh::{u32_bytes, vertex_bytes};

/// Smallest side of a proxy box, so flat meshes (planes) still get a volume.
const MIN_PROXY_SIDE: f32 = 1e-3;

pub(crate) struct GpuMesh {
    pub vertices: Buffer,
    pub indices: Buffer,
    pub index_count: u32,
    pub closed: bool,
    /// Axis-aligned bounds in local space.
    pub min: Vec3,
    pub max: Vec3,
    /// The bounding box as a mesh (`None` on the proxy itself).
    pub proxy: Option<Box<GpuMesh>>,
}

impl GpuMesh {
    /// Uploads `mesh` (which must not be empty) together with its bounding-box proxy.
    pub fn upload(device: &Device, mesh: &FlatMesh) -> Self {
        let (min, max) = bounds(mesh);
        let mut gpu = Self::buffers(device, mesh, min, max);
        gpu.proxy = proxy_box(min, max).map(|b| Box::new(Self::buffers(device, &b, min, max)));
        gpu
    }

    fn buffers(device: &Device, mesh: &FlatMesh, min: Vec3, max: Vec3) -> Self {
        Self {
            vertices: device.create_buffer_init(&BufferInitDescriptor {
                label: Some("mesh_vertices"),
                contents: &vertex_bytes(mesh),
                usage: BufferUsages::VERTEX,
            }),
            indices: device.create_buffer_init(&BufferInitDescriptor {
                label: Some("mesh_indices"),
                contents: &u32_bytes(&mesh.indices),
                usage: BufferUsages::INDEX,
            }),
            index_count: u32::try_from(mesh.indices.len()).expect("index count fits u32"),
            closed: mesh.closed,
            min,
            max,
            proxy: None,
        }
    }

    /// GPU memory of the buffers, the proxy box included.
    pub fn bytes(&self) -> u64 {
        self.vertices.size()
            + self.indices.size()
            + self.proxy.as_ref().map_or(0, |proxy| proxy.bytes())
    }

    /// Centre and radius of the bounding sphere.
    pub fn sphere(&self) -> (Vec3, f32) {
        (
            (self.min + self.max) * 0.5,
            (self.max - self.min).length() * 0.5,
        )
    }
}

fn bounds(mesh: &FlatMesh) -> (Vec3, Vec3) {
    mesh.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(lo, hi), p| (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p))),
    )
}

/// The box `min..max` as a flat mesh (12 triangles), or `None` if the kernel refuses it.
fn proxy_box(min: Vec3, max: Vec3) -> Option<FlatMesh> {
    let size = (max - min).max(Vec3::splat(MIN_PROXY_SIDE));
    let centre = (min + max) * 0.5;
    let mut flat = primitives::cuboid(size.as_dvec3()).ok()?.flat_mesh();
    for p in &mut flat.positions {
        *p = (Vec3::from(*p) + centre).to_array();
    }
    Some(flat)
}
