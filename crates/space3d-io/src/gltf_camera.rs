//! glTF cameras: the first perspective camera gives the view its point of view.
//!
//! The scene has no camera node (see ADR-0165): only the viewport's orbit camera and the global
//! lens. A camera of the file is therefore read as a pose in world space (position and viewing
//! direction) plus its vertical field of view; roll and the clipping planes are dropped.

use glam::{DMat4, DVec3};
use gltf::camera::Projection;
use space3d_core::ImportedCamera;

/// The pose of `camera` for a node whose world matrix is `world`; `None` for an orthographic
/// camera or a node whose matrix has no usable direction or position.
pub(crate) fn from_node(camera: &gltf::Camera, world: &DMat4) -> Option<ImportedCamera> {
    let Projection::Perspective(perspective) = camera.projection() else {
        return None;
    };
    let eye = world.w_axis.truncate();
    // A glTF camera looks along its local -Z.
    let forward = -world.transform_vector3(DVec3::Z);
    if !eye.is_finite() || !forward.is_finite() || forward.length_squared() < 1e-24 {
        return None;
    }
    Some(ImportedCamera {
        eye,
        forward: forward.normalize(),
        yfov: Some(f64::from(perspective.yfov())),
    })
}
