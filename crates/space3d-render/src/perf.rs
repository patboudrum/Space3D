//! What a frame cost and drew (profiling), culling of plain objects, and the rule that gives
//! back GPU memory that a bigger scene once needed (P9.5).

use std::time::{Duration, Instant};

use glam::DVec3;

use crate::cull::View;
use crate::gpu_mesh::GpuMesh;
use crate::gpu_timer::GpuTimes;
use crate::mesh::DrawObject;

/// Objects covering fewer pixels than this (diameter) are not drawn.
const MIN_OBJECT_PIXELS: f64 = 0.5;

/// How long a buffer must stay oversized before it is shrunk.
pub(crate) const SHRINK_AFTER: Duration = Duration::from_secs(5);

/// A buffer is oversized when it is at least this many times what the frame needs.
const SHRINK_FACTOR: u64 = 4;

/// Cost and content of the last frame drawn by [`ViewportRenderer`](crate::ViewportRenderer).
/// Times are CPU times: the GPU works on after the frame is submitted.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrameStats {
    /// Milliseconds spent culling and packing the instances.
    pub prepare_ms: f32,
    /// Milliseconds of the whole call (uniforms, recording, submit), `prepare_ms` included.
    pub total_ms: f32,
    /// Draw calls recorded in the main pass.
    pub draw_calls: u32,
    /// Triangles submitted in the main pass (objects and instances).
    pub triangles: u64,
    /// Plain objects sent to the main pass.
    pub objects_drawn: u32,
    /// Plain objects left out: outside the view or too small to be seen.
    pub objects_culled: u32,
    /// Of the objects drawn, those drawn with a coarser mesh because they look small.
    pub objects_reduced: u32,
    /// GPU memory of the uploaded meshes, in bytes.
    pub mesh_bytes: u64,
    /// GPU memory of the per-frame buffers (instances, object blocks), in bytes.
    pub buffer_bytes: u64,
    /// GPU memory of the colour, depth and scene targets of the view, in bytes.
    pub target_bytes: u64,
    /// GPU time per stage of the latest frame that finished (a frame or two old); `None` when
    /// the device has no timestamp queries or nothing has been measured yet.
    pub gpu: Option<GpuTimes>,
}

/// What the main pass does with each of `drawable`: `None` to skip it, `Some(level)` to draw
/// version `level` of its mesh (0 = whole; see `GpuMesh::level_for`). Planets, stars and selected
/// objects are always drawn whole (impostors have no useful bounds, and a selection must stay
/// visible and editable); the others are skipped when entirely outside the view or covering
/// under half a pixel, and otherwise drawn with a coarser mesh when they look small (unless `lod` is
/// off).
pub(crate) fn detail(
    drawable: &[(&DrawObject, &GpuMesh)],
    view: &View,
    lod: bool,
) -> Vec<Option<usize>> {
    drawable
        .iter()
        .map(|(object, mesh)| {
            if object.planet.is_some() || object.star.is_some() || object.selected {
                return Some(0);
            }
            let (local_centre, local_radius) = mesh.sphere();
            let m = &object.world;
            let scale = m
                .x_axis
                .truncate()
                .length()
                .max(m.y_axis.truncate().length())
                .max(m.z_axis.truncate().length());
            let centre: DVec3 = m.transform_point3(local_centre.as_dvec3());
            let radius = f64::from(local_radius) * scale;
            // A degenerate or non-finite transform is left to the GPU.
            if !(centre.is_finite() && radius.is_finite()) {
                return Some(0);
            }
            view.pixel_size(centre, radius)
                .filter(|pixels| *pixels >= MIN_OBJECT_PIXELS)
                .map(|pixels| if lod { mesh.level_for(pixels) } else { 0 })
        })
        .collect()
}

/// Decides when a buffer that only ever grew should get smaller.
#[derive(Debug, Default)]
pub(crate) struct ShrinkGuard {
    oversized_since: Option<Instant>,
}

impl ShrinkGuard {
    /// Called every frame with the size of the buffer and what the frame needs; the new size
    /// (a power of two, never under `floor`) once the buffer has stayed at least four times too
    /// big for [`SHRINK_AFTER`].
    pub fn check(&mut self, now: Instant, capacity: u64, needed: u64, floor: u64) -> Option<u64> {
        let target = needed.max(1).next_power_of_two().max(floor);
        if capacity < target.saturating_mul(SHRINK_FACTOR) {
            self.oversized_since = None;
            return None;
        }
        let since = *self.oversized_since.get_or_insert(now);
        if now.duration_since(since) < SHRINK_AFTER {
            return None;
        }
        self.oversized_since = None;
        Some(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_buffer_shrinks_only_after_staying_oversized() {
        let mut guard = ShrinkGuard::default();
        let t0 = Instant::now();
        assert_eq!(guard.check(t0, 1 << 20, 100, 1 << 10), None);
        assert_eq!(
            guard.check(t0 + Duration::from_secs(2), 1 << 20, 100, 1 << 10),
            None
        );
        assert_eq!(
            guard.check(t0 + SHRINK_AFTER, 1 << 20, 100, 1 << 10),
            Some(1 << 10)
        );
    }

    #[test]
    fn a_busy_frame_restarts_the_wait() {
        let mut guard = ShrinkGuard::default();
        let t0 = Instant::now();
        assert_eq!(guard.check(t0, 1 << 20, 100, 16), None);
        // A big frame in between: not oversized any more.
        assert_eq!(
            guard.check(t0 + Duration::from_secs(3), 1 << 20, 1 << 19, 16),
            None
        );
        assert_eq!(
            guard.check(t0 + Duration::from_secs(4), 1 << 20, 100, 16),
            None
        );
        assert_eq!(
            guard.check(t0 + Duration::from_secs(8), 1 << 20, 100, 16),
            None
        );
        assert_eq!(
            guard.check(t0 + Duration::from_secs(9), 1 << 20, 100, 16),
            Some(128)
        );
    }

    #[test]
    fn a_buffer_near_its_need_or_at_the_floor_is_left_alone() {
        let mut guard = ShrinkGuard::default();
        let t0 = Instant::now();
        let late = t0 + SHRINK_AFTER * 4;
        assert_eq!(guard.check(t0, 1024, 600, 16), None);
        assert_eq!(guard.check(late, 1024, 600, 16), None);
        assert_eq!(guard.check(t0, 64, 0, 64), None);
        assert_eq!(guard.check(late, 64, 0, 64), None);
    }
}
