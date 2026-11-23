//! An uploaded mesh: GPU buffers, bounds, the coarser versions that stand in for it at a distance
//! (plain objects) and the box that does the same for instances.

use glam::Vec3;
use space3d_mesh::{FlatMesh, primitives};
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{Buffer, BufferUsages, Device};

use crate::mesh::{u32_bytes, vertex_bytes};

/// Smallest side of a proxy box, so flat meshes (planes) still get a volume.
const MIN_PROXY_SIDE: f32 = 1e-3;

/// Cells along the longest side of the bounding box, finest first, for each coarser version.
const LOD_CELLS: [u32; 4] = [48, 24, 12, 6];

/// A coarser version is used while one of its cells covers at most this many pixels.
const LOD_PIXELS_PER_CELL: f64 = 3.0;

/// Meshes with fewer triangles are always drawn whole: a coarser version would save nothing.
const LOD_MIN_TRIANGLES: usize = 300;

/// A coarser version is kept only if it has at most this fraction of the one before it.
const LOD_MIN_GAIN: f64 = 0.6;

/// Fewer triangles than this is no shape any more: the level is dropped.
const LOD_MIN_RESULT: usize = 8;

/// A coarser version of a mesh, and how small the object must look to be drawn with it.
pub(crate) struct Lod {
    /// Largest diameter in pixels (of the bounding sphere) at which this version is used.
    pub max_pixels: f64,
    pub mesh: GpuMesh,
}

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
    /// Coarser versions, finest first (empty on the versions themselves and on small meshes).
    pub lods: Vec<Lod>,
}

impl GpuMesh {
    /// Uploads `mesh` (which must not be empty) together with its bounding-box proxy.
    pub fn upload(device: &Device, mesh: &FlatMesh) -> Self {
        let (min, max) = bounds(mesh);
        let mut gpu = Self::buffers(device, mesh, min, max);
        gpu.proxy = proxy_box(min, max).map(|b| Box::new(Self::buffers(device, &b, min, max)));
        gpu.lods = lod_meshes(mesh)
            .iter()
            .map(|(cells, coarse)| Lod {
                max_pixels: LOD_PIXELS_PER_CELL * f64::from(*cells),
                mesh: Self::buffers(device, coarse, min, max),
            })
            .collect();
        gpu
    }

    /// The version to draw for an object whose bounding sphere covers `pixels` on screen:
    /// 0 is the whole mesh, `i` the `i`-th of [`Self::lods`].
    pub fn level_for(&self, pixels: f64) -> usize {
        self.lods
            .iter()
            .take_while(|lod| pixels <= lod.max_pixels)
            .count()
    }

    /// The mesh of level `level` (see [`Self::level_for`]); the whole mesh if it is out of range.
    pub fn level(&self, level: usize) -> &GpuMesh {
        level
            .checked_sub(1)
            .and_then(|i| self.lods.get(i))
            .map_or(self, |lod| &lod.mesh)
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
            lods: Vec::new(),
        }
    }

    /// GPU memory of the buffers, the proxy box and the coarser versions included.
    pub fn bytes(&self) -> u64 {
        self.vertices.size()
            + self.indices.size()
            + self.proxy.as_ref().map_or(0, |proxy| proxy.bytes())
            + self.lods.iter().map(|lod| lod.mesh.bytes()).sum::<u64>()
    }

    /// Centre and radius of the bounding sphere.
    pub fn sphere(&self) -> (Vec3, f32) {
        (
            (self.min + self.max) * 0.5,
            (self.max - self.min).length() * 0.5,
        )
    }
}

/// The coarser versions worth keeping, as `(cells, mesh)`, finest first.
fn lod_meshes(mesh: &FlatMesh) -> Vec<(u32, FlatMesh)> {
    let mut kept: Vec<(u32, FlatMesh)> = Vec::new();
    let mut previous = mesh.indices.len() / 3;
    if previous < LOD_MIN_TRIANGLES {
        return kept;
    }
    for cells in LOD_CELLS {
        let coarse = mesh.simplified(cells);
        let count = coarse.indices.len() / 3;
        if count < LOD_MIN_RESULT {
            break;
        }
        if count as f64 <= previous as f64 * LOD_MIN_GAIN {
            previous = count;
            kept.push((cells, coarse));
        }
    }
    kept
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
