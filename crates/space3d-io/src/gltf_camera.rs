//! glTF cameras: the first perspective camera gives the view its point of view.
//!
//! The scene has no camera node (see ADR-0165): only the viewport's orbit camera and the global
//! lens. A camera of the file is therefore read as a pose in world space (position and viewing
//! direction) plus its vertical field of view; roll and the clipping planes are dropped.

use glam::{DMat3, DMat4, DQuat, DVec3};
use gltf::camera::Projection;
use space3d_core::ImportedCamera;

use crate::exchange::ModelIoError;

/// Distance of the near clipping plane written for an exported view, in scene metres.
const EXPORT_NEAR: f64 = 0.1;

/// Name of the camera node an export writes.
pub(crate) const NODE_NAME: &str = "Camera";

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

/// The viewport's point of view, to be written as a glTF camera next to the scene.
///
/// The orbit camera has a position, a viewing direction, an up direction and a vertical field of
/// view; the clipping planes are not part of it (the near plane is a fixed 10 cm, the far plane
/// is infinite, which glTF allows).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExportCamera {
    /// Position in the scene's world space.
    pub eye: DVec3,
    /// Direction the camera looks along (any length).
    pub forward: DVec3,
    /// A direction that is up on screen (any length, not along `forward`).
    pub up: DVec3,
    /// Vertical field of view, in radians (strictly between 0 and π).
    pub yfov: f64,
    near: f64,
}

impl ExportCamera {
    /// A view at `eye` looking along `forward`, `up` being up on screen.
    pub fn new(eye: DVec3, forward: DVec3, up: DVec3, yfov: f64) -> Self {
        Self {
            eye,
            forward,
            up,
            yfov,
            near: EXPORT_NEAR,
        }
    }

    /// The same view with its lengths divided by `unit` (a file in other units than metres).
    pub(crate) fn scaled(self, eye: DVec3, forward: DVec3, up: DVec3, unit: f64) -> Self {
        Self {
            eye,
            forward,
            up,
            yfov: self.yfov,
            near: self.near / unit,
        }
    }

    /// Distance of the near plane, in the file's units.
    pub(crate) fn near(&self) -> f64 {
        self.near
    }

    /// Where the camera node stands: its position and the rotation that turns the camera's own
    /// axes (looking along -Z, up along +Y) onto the view. Refuses a view that is not finite,
    /// has no direction, or whose up is along its direction.
    pub(crate) fn pose(&self) -> Result<(DVec3, DQuat), ModelIoError> {
        let refused = || ModelIoError::NotFinite {
            node: Some(NODE_NAME.to_string()),
        };
        let forward = self.forward.normalize_or_zero();
        let right = forward.cross(self.up).normalize_or_zero();
        let valid = self.eye.is_finite()
            && forward != DVec3::ZERO
            && right != DVec3::ZERO
            && self.yfov.is_finite()
            && self.yfov > 0.0
            && self.yfov < std::f64::consts::PI
            && self.near.is_finite()
            && self.near > 0.0;
        if !valid {
            return Err(refused());
        }
        let up = right.cross(forward);
        let rotation = DQuat::from_mat3(&DMat3::from_cols(right, up, -forward)).normalize();
        Ok((self.eye, rotation))
    }
}
