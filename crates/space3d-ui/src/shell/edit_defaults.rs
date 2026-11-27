//! Where and with what seed a new node starts.

use glam::DVec3;
use space3d_core::{NodeKind, Transform};

/// Seed of a freshly added generator: distinct for every node, and reproducible.
pub(super) fn default_seed(id: space3d_core::NodeId) -> u64 {
    // Fibonacci hashing spreads consecutive ids over the whole 64-bit range.
    id.raw().wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// Radius of a new planet, in scene units (the node's scale).
pub(super) const NEW_PLANET_RADIUS: f64 = 1.5;

/// Radius of a new star, in scene units (the node's scale).
pub(super) const NEW_STAR_RADIUS: f64 = 2.0;

/// Where a new planet or star starts: scaled to its radius, resting on the ground plane at the
/// top level.
pub(super) fn sphere_transform(radius: f64, at_top_level: bool) -> Transform {
    let height = if at_top_level { radius } else { 0.0 };
    Transform {
        translation: DVec3::new(0.0, height, 0.0),
        scale: DVec3::splat(radius),
        ..Transform::IDENTITY
    }
}

/// Where a new node starts: meshes rest on the ground plane when added at the top level.
pub(super) fn initial_transform(kind: NodeKind, at_top_level: bool) -> Transform {
    match kind {
        NodeKind::Mesh(primitive) if at_top_level => {
            Transform::from_translation(DVec3::new(0.0, -primitive.min_y(), 0.0))
        }
        _ => Transform::IDENTITY,
    }
}
