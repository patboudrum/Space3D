//! Instances as shadow casters: every instance is a candidate, in view or not (a tower behind the
//! camera still shades the street in front of it), and each cascade only receives the ones that
//! can put depth in its map.
//!
//! Levels of detail follow the main pass: an instance in view has the level it is drawn at, one
//! out of view the level its distance gives. Too small to draw means too small to cast.

use std::collections::HashMap;

use glam::DVec3;

use crate::cull::View;
use crate::gpu_mesh::GpuMesh;
use crate::instances::{
    INSTANCE_STRIDE, InstanceBatch, bucket_of, levels_of, push_instance, world_sphere,
};
use crate::mesh::MeshKey;
use crate::shadow::{Cascade, Sphere};

/// One instance that may cast, found before the cascades are fitted.
pub(crate) struct Caster {
    /// Bounding sphere, relative to the eye.
    pub sphere: Sphere,
    batch: u32,
    index: u32,
    /// Level of detail (see [`bucket_of`]).
    bucket: u32,
}

/// The casters among the instances of `batches`, in batch order.
pub(crate) fn casters(
    batches: &[InstanceBatch],
    meshes: &HashMap<MeshKey, GpuMesh>,
    view: &View,
    eye: DVec3,
) -> Vec<Caster> {
    let mut out = Vec::new();
    for (b, batch) in batches.iter().enumerate() {
        let levels = levels_of(batch, meshes);
        let Some(&(_, first)) = levels.first() else {
            continue;
        };
        let local = first.sphere();
        for (i, instance) in batch.instances.iter().enumerate() {
            let (centre, radius, _) = world_sphere(local, instance);
            let pixels = view
                .pixel_size(centre, radius)
                .unwrap_or_else(|| view.pixel_size_anywhere(centre, radius));
            let Some(bucket) = bucket_of(batch, &levels, pixels as f32) else {
                continue;
            };
            out.push(Caster {
                sphere: (centre - eye, radius),
                batch: u32::try_from(b).expect("batch count fits u32"),
                index: u32::try_from(i).expect("instance count fits u32"),
                bucket: u32::try_from(bucket).expect("level count fits u32"),
            });
        }
    }
    out
}

/// One instanced draw into a cascade's map: the instances `first..first + count` of the buffer.
pub(crate) struct ShadowDraw<'a> {
    pub mesh: &'a GpuMesh,
    pub first: u32,
    pub count: u32,
}

/// The instanced draws of every cascade, with the instance data they read.
pub(crate) struct ShadowInstances<'a> {
    /// Packed like [`Prepared::bytes`](crate::instances::Prepared), to go after the main pass's.
    pub bytes: Vec<u8>,
    /// Draws of each cascade, in cascade order.
    pub cascades: Vec<Vec<ShadowDraw<'a>>>,
}

impl ShadowInstances<'_> {
    /// Instances sent to each cascade.
    pub fn counts(&self) -> Vec<usize> {
        self.cascades
            .iter()
            .map(|draws| draws.iter().map(|d| d.count as usize).sum())
            .collect()
    }
}

/// Sorts `casters` into the cascades they reach, one draw per level of detail and cascade.
/// `base` is the number of instances already in the buffer, which the draws' `first` skips.
pub(crate) fn prepare<'a>(
    batches: &[InstanceBatch],
    meshes: &'a HashMap<MeshKey, GpuMesh>,
    view: &View,
    (casters, cascades): (&[Caster], &[Cascade]),
    base: u32,
) -> ShadowInstances<'a> {
    let mut out = ShadowInstances {
        bytes: Vec::new(),
        cascades: cascades.iter().map(|_| Vec::new()).collect(),
    };
    for group in casters.chunk_by(|a, b| a.batch == b.batch) {
        let batch = &batches[group[0].batch as usize];
        let levels = levels_of(batch, meshes);
        let Some(&(_, first)) = levels.first() else {
            continue;
        };
        let local = first.sphere();
        // Per cascade, one bucket per level plus the bounding box.
        let mut buckets: Vec<Vec<Vec<u8>>> =
            vec![vec![Vec::new(); levels.len() + 1]; cascades.len()];
        for caster in group {
            let instance = &batch.instances[caster.index as usize];
            let (_, _, linear) = world_sphere(local, instance);
            for (cascade, bucket) in cascades.iter().zip(&mut buckets) {
                if cascade.bounds.reaches(caster.sphere.0, caster.sphere.1) {
                    push_instance(&mut bucket[caster.bucket as usize], instance, linear, view);
                }
            }
        }
        for (draws, per_level) in out.cascades.iter_mut().zip(buckets) {
            for (i, bytes) in per_level.into_iter().enumerate() {
                let count = bytes.len() / INSTANCE_STRIDE as usize;
                let mesh = match levels.get(i) {
                    Some(&(_, m)) => Some(m),
                    None => first.proxy.as_deref(),
                };
                let Some(mesh) = mesh.filter(|_| count > 0) else {
                    continue;
                };
                let at = base as usize + out.bytes.len() / INSTANCE_STRIDE as usize;
                draws.push(ShadowDraw {
                    mesh,
                    first: u32::try_from(at).expect("instance count fits u32"),
                    count: u32::try_from(count).expect("instance count fits u32"),
                });
                out.bytes.extend(bytes);
            }
        }
    }
    out
}
