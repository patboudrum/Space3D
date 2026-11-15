//! Local volumes of haze: a sphere or a box of homogeneous participating medium attached to a
//! node. The node's transform places, scales and rotates the unit shape (radius 1 / half-side 1),
//! so a scaled sphere is an ellipsoid. Only the path tracer draws volumes for now.

use thiserror::Error;

use crate::fog::MAX_FOG_GLOW;

/// Smallest and largest extinction per world unit.
pub const VOLUME_DENSITY_RANGE: (f32, f32) = (1e-4, 1e4);

/// Why a [`VolumeParams`] was refused.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum VolumeError {
    /// A number is NaN, infinite or outside its range (the field name is given).
    #[error("volume parameter `{0}` is out of range")]
    OutOfRange(&'static str),
}

/// What a volume's unit shape is, in its local space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum VolumeShape {
    /// The unit ball (radius 1): scale the node for a bigger sphere, or an ellipsoid.
    Sphere,
    /// The cube `[-1, 1]` on every axis: scale and rotate the node for any box.
    Box,
}

impl VolumeShape {
    /// Every shape, in menu order.
    pub const ALL: [VolumeShape; 2] = [VolumeShape::Sphere, VolumeShape::Box];

    /// Stable lowercase id (file format, i18n keys).
    pub fn id(self) -> &'static str {
        match self {
            Self::Sphere => "sphere",
            Self::Box => "box",
        }
    }

    /// The shape called `id`, if there is one.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }
}

/// The medium inside a volume node. Plain data: the editor changes it through an undo-able
/// command, the path tracer reads it with the node's world matrix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VolumeParams {
    /// The shape of the volume.
    pub shape: VolumeShape,
    /// Extinction per world unit, `1e-4..=1e4`: 0.05 is a faint haze, 1 a dense cloud over a unit.
    pub density: f32,
    /// Scattering albedo, each channel in `0..=1`: white scatters everything, black only
    /// absorbs (smoke).
    pub color: [f32; 3],
    /// How far forward the medium throws its light, `0..=2` (0 = evenly in every direction).
    pub glow: f32,
}

impl Default for VolumeParams {
    /// A white, evenly scattering sphere of light haze.
    fn default() -> Self {
        Self {
            shape: VolumeShape::Sphere,
            density: 0.1,
            color: [1.0; 3],
            glow: 0.0,
        }
    }
}

impl VolumeParams {
    /// Checks every number: finite and inside its documented range.
    pub fn validate(&self) -> Result<(), VolumeError> {
        let in_range = |v: f32, (lo, hi): (f32, f32)| v.is_finite() && (lo..=hi).contains(&v);
        let checks = [
            ("density", in_range(self.density, VOLUME_DENSITY_RANGE)),
            ("color", self.color.iter().all(|&c| in_range(c, (0.0, 1.0)))),
            ("glow", in_range(self.glow, (0.0, MAX_FOG_GLOW))),
        ];
        match checks.iter().find(|(_, ok)| !ok) {
            Some((name, _)) => Err(VolumeError::OutOfRange(name)),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_valid() {
        assert_eq!(VolumeParams::default().validate(), Ok(()));
    }

    #[test]
    fn every_bad_number_is_named() {
        let ok = VolumeParams::default();
        let cases = [
            (VolumeParams { density: 0.0, ..ok }, "density"),
            (
                VolumeParams {
                    density: f32::NAN,
                    ..ok
                },
                "density",
            ),
            (
                VolumeParams {
                    color: [0.5, 1.5, 0.5],
                    ..ok
                },
                "color",
            ),
            (VolumeParams { glow: 2.5, ..ok }, "glow"),
            (
                VolumeParams {
                    glow: f32::INFINITY,
                    ..ok
                },
                "glow",
            ),
        ];
        for (params, name) in cases {
            assert_eq!(params.validate(), Err(VolumeError::OutOfRange(name)));
        }
    }

    #[test]
    fn shape_ids_round_trip() {
        for shape in VolumeShape::ALL {
            assert_eq!(VolumeShape::from_id(shape.id()), Some(shape));
        }
        assert_eq!(VolumeShape::from_id("torus"), None);
    }
}
