//! Ray picking against the meshes of a scene (CPU, f64).

use glam::DVec3;
use space3d_mesh::FaceId;

use crate::scene::{NodeId, Scene};

/// A half-line in world space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    /// Start of the ray.
    pub origin: DVec3,
    /// Direction (need not be normalised).
    pub dir: DVec3,
}

/// What a ray hit first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pick {
    /// The mesh node that was hit.
    pub node: NodeId,
    /// The face of the node's *base* mesh that was hit (a face of a mirror or array copy reports
    /// the face it was copied from), i.e. the face an editor selects. `None` when the face was
    /// built by a boolean modifier and belongs to no base face.
    pub face: Option<FaceId>,
    /// Distance along the (world) ray, in units of `dir`.
    pub t: f64,
}

/// Nearest mesh node under `ray`, or `None`. Nodes with a singular transform are skipped.
pub fn pick(scene: &Scene, ray: Ray) -> Option<Pick> {
    let mut best: Option<Pick> = None;
    for (id, _) in scene.walk() {
        let Some(node) = scene.node(id) else { continue };
        let Some(mesh) = node.mesh() else {
            continue;
        };
        let Some(world) = scene.world_matrix(id) else {
            continue;
        };
        if world.determinant().abs() < 1e-18 {
            continue;
        }
        // Ray in local space: the parameter `t` is the same as in world space because the
        // direction is transformed without renormalisation.
        let inverse = world.inverse();
        let origin = inverse.transform_point3(ray.origin);
        let dir = inverse.transform_vector3(ray.dir);
        if let Some(hit) = mesh.raycast(origin, dir)
            && best.is_none_or(|b| hit.t < b.t)
        {
            best = Some(Pick {
                node: id,
                face: node
                    .base_face(hit.face.index() as u32)
                    .map(|f| FaceId::from_index(f as usize)),
                t: hit.t,
            });
        }
    }
    best
}
