//! World-space bounding box of some objects (what "frame the camera on them" needs).

use glam::DVec3;

use super::{NodeId, Scene};

impl Scene {
    /// Axis-aligned box `(min, max)` in world space around the meshes of `roots` and everything
    /// below them (modifiers included, as drawn). `None` when there is no geometry, or when a
    /// transform makes it non-finite.
    pub fn world_bounds(&self, roots: &[NodeId]) -> Option<(DVec3, DVec3)> {
        let mut bounds: Option<(DVec3, DVec3)> = None;
        let mut stack: Vec<NodeId> = roots.to_vec();
        while let Some(id) = stack.pop() {
            let Some(node) = self.node(id) else {
                continue;
            };
            stack.extend(self.children(Some(id)));
            let (Some(mesh), Some(world)) = (node.mesh(), self.world_matrix(id)) else {
                continue;
            };
            for &p in mesh.positions() {
                let p = world.transform_point3(p);
                if !p.is_finite() {
                    return None;
                }
                bounds = Some(match bounds {
                    Some((lo, hi)) => (lo.min(p), hi.max(p)),
                    None => (p, p),
                });
            }
        }
        bounds
    }
}
