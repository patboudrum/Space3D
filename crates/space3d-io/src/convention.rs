//! The unit and the vertical axis a model file is written in, against the scene's own
//! (Y-up, right-handed, one unit = one metre).
//!
//! The conversion is applied to the top-level nodes only: a uniform scale and a quarter turn
//! compose exactly with any local transform (`scale`, `rotation`, `translation`), and what hangs
//! below follows through the hierarchy. No vertex is touched, so the meshes stay as they were.

use glam::{DQuat, DVec3};
use space3d_core::{ImportedCamera, Transform};

use crate::exchange::ModelIoError;
use crate::gltf_camera::ExportCamera;

/// Smallest and largest accepted [`ModelConvention::unit`] (a micrometre to a megametre).
pub const UNIT_RANGE: (f64, f64) = (1e-6, 1e6);

/// Which axis of the file points up. The scene's is Y; both choices keep the handedness.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum UpAxis {
    /// Y is up: glTF (by its specification), most OBJ files.
    #[default]
    Y,
    /// Z is up: CAD, Blender's own space, many scientific tools.
    Z,
}

/// How a file's coordinates relate to the scene's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelConvention {
    /// Scene units (metres) in one unit of the file: `0.01` for a file in centimetres. An import
    /// multiplies by it, an export divides by it.
    pub unit: f64,
    /// The file's vertical axis.
    pub up: UpAxis,
}

impl Default for ModelConvention {
    fn default() -> Self {
        Self::SCENE
    }
}

impl ModelConvention {
    /// The scene's own convention: metres, Y up. Nothing changes.
    pub const SCENE: Self = Self {
        unit: 1.0,
        up: UpAxis::Y,
    };

    /// `true` if converting changes nothing.
    pub fn is_identity(&self) -> bool {
        *self == Self::SCENE
    }

    /// Refuses a unit that is not a finite number within [`UNIT_RANGE`].
    pub fn check(&self) -> Result<(), ModelIoError> {
        let (low, high) = UNIT_RANGE;
        if self.unit.is_finite() && (low..=high).contains(&self.unit) {
            Ok(())
        } else {
            Err(ModelIoError::InvalidUnit { unit: self.unit })
        }
    }

    /// A file's top-level transform seen from the scene.
    pub(crate) fn to_scene(self, transform: &Transform) -> Transform {
        let turn = match self.up {
            UpAxis::Y => DQuat::IDENTITY,
            UpAxis::Z => DQuat::from_rotation_x(-std::f64::consts::FRAC_PI_2),
        };
        compose(self.unit, turn, transform)
    }

    /// A camera pose of the file seen from the scene.
    pub(crate) fn camera_to_scene(self, camera: &ImportedCamera) -> ImportedCamera {
        let turn = match self.up {
            UpAxis::Y => DQuat::IDENTITY,
            UpAxis::Z => DQuat::from_rotation_x(-std::f64::consts::FRAC_PI_2),
        };
        ImportedCamera {
            eye: turn * camera.eye * self.unit,
            forward: turn * camera.forward,
            yfov: camera.yfov,
        }
    }

    /// A camera of the scene seen from the file (the inverse of [`Self::camera_to_scene`]).
    pub(crate) fn camera_to_file(self, camera: &ExportCamera) -> ExportCamera {
        let turn = match self.up {
            UpAxis::Y => DQuat::IDENTITY,
            UpAxis::Z => DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2),
        };
        camera.scaled(
            turn * camera.eye / self.unit,
            turn * camera.forward,
            turn * camera.up,
            self.unit,
        )
    }

    /// A scene's top-level transform seen from the file (the inverse of [`Self::to_scene`]).
    pub(crate) fn to_file(self, transform: &Transform) -> Transform {
        let turn = match self.up {
            UpAxis::Y => DQuat::IDENTITY,
            UpAxis::Z => DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2),
        };
        compose(1.0 / self.unit, turn, transform)
    }
}

/// `scale · turn` applied after `transform`: the translation is scaled and turned, the rotation
/// turned, the scale multiplied. Exact for any `transform`, shear-free.
fn compose(scale: f64, turn: DQuat, transform: &Transform) -> Transform {
    let moved: DVec3 = turn * transform.translation * scale;
    Transform {
        translation: moved,
        rotation: (turn * transform.rotation).normalize(),
        scale: transform.scale * scale,
    }
}
