//! Local volumes of haze: a sphere or a box of homogeneous participating medium attached to a
//! node. The node's transform places, scales and rotates the unit shape (radius 1 / half-side 1),
//! so a scaled sphere is an ellipsoid. Only the path tracer draws volumes for now.
//!
//! The density can vary inside the shape: a soft edge (it fades towards the surface) and a noise
//! (patches and gaps, the fog's [`FogNoise`] carried by the volume).

use thiserror::Error;

use crate::fog::MAX_FOG_GLOW;
use crate::fog_noise::FogNoise;

/// Henyey-Greenstein asymmetry for a `glow` of 1; the viewport's fog glow uses a fixed 0.55.
const ANISOTROPY_PER_GLOW: f32 = 0.45;
/// Most asymmetric phase function (a strictly forward one cannot be sampled).
const MAX_ANISOTROPY: f32 = 0.9;

/// Asymmetry `g` of the Henyey-Greenstein phase function for a medium's `glow`: 0 scatters evenly
/// in every direction, towards 1 the medium throws its light on along the ray. The path tracer
/// and the viewport's volumes both read the glow through it.
pub fn glow_anisotropy(glow: f32) -> f32 {
    (glow * ANISOTROPY_PER_GLOW).clamp(0.0, MAX_ANISOTROPY)
}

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
    /// Soft edge, `0..=1`: the density fades to nothing over this share of the unit shape's
    /// radius (counted from the surface inwards, smoothstep). 0 = a sharp edge, the density is
    /// constant up to the surface; 1 = it fades from the centre.
    pub edge: f32,
    /// Patches and gaps in the density, in the volume's own space (the pattern follows the node
    /// when it moves, turns or scales); `noise.scale` is a size in world units at the node's
    /// mean scale. `amount` 0 (the default) = no noise.
    pub noise: FogNoise,
}

impl Default for VolumeParams {
    /// A white, evenly scattering sphere of light haze.
    fn default() -> Self {
        Self {
            shape: VolumeShape::Sphere,
            density: 0.1,
            color: [1.0; 3],
            glow: 0.0,
            edge: 0.0,
            noise: FogNoise::default(),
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
            ("edge", in_range(self.edge, (0.0, 1.0))),
            ("noise", self.noise.is_valid()),
        ];
        match checks.iter().find(|(_, ok)| !ok) {
            Some((name, _)) => Err(VolumeError::OutOfRange(name)),
            None => Ok(()),
        }
    }

    /// Reference implementation (the shader mirrors it): the density multiplier at `local`, a
    /// position in the unit shape's space, for a node whose mean scale is `size`. The soft edge
    /// (1 inside, 0 at the surface) times the noise (`0..=noise.max_factor()`); 1 when neither is
    /// set.
    pub fn factor(&self, local: [f64; 3], size: f64) -> f32 {
        let reach = match self.shape {
            VolumeShape::Sphere => local.iter().map(|c| c * c).sum::<f64>().sqrt(),
            VolumeShape::Box => local.iter().fold(0.0, |m, c| c.abs().max(m)),
        };
        let mut factor = 1.0;
        if self.edge > 0.0 {
            let s = ((1.0 - reach) / f64::from(self.edge)).clamp(0.0, 1.0);
            factor = (s * s * (3.0 - 2.0 * s)) as f32;
        }
        factor * self.noise.factor(local.map(|c| c * size))
    }

    /// Whether the density varies inside the shape (the tracer then samples it by delta tracking).
    pub fn is_heterogeneous(&self) -> bool {
        self.edge > 0.0 || self.noise.is_active()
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
            (VolumeParams { edge: 1.1, ..ok }, "edge"),
            (
                VolumeParams {
                    edge: f32::NAN,
                    ..ok
                },
                "edge",
            ),
            (
                VolumeParams {
                    noise: FogNoise {
                        octaves: 0,
                        ..FogNoise::default()
                    },
                    ..ok
                },
                "noise",
            ),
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
    fn the_glow_bends_the_phase_function_up_to_a_cap() {
        assert_eq!(glow_anisotropy(0.0), 0.0);
        assert_eq!(glow_anisotropy(1.0), 0.45);
        assert_eq!(glow_anisotropy(2.0), 0.9);
        assert_eq!(glow_anisotropy(50.0), 0.9);
    }

    #[test]
    fn shape_ids_round_trip() {
        for shape in VolumeShape::ALL {
            assert_eq!(VolumeShape::from_id(shape.id()), Some(shape));
        }
        assert_eq!(VolumeShape::from_id("torus"), None);
    }

    #[test]
    fn a_plain_volume_has_a_constant_density() {
        let v = VolumeParams::default();
        assert!(!v.is_heterogeneous());
        for at in [[0.0; 3], [0.5, -0.3, 0.2], [0.99, 0.0, 0.0]] {
            assert_eq!(v.factor(at, 5.0), 1.0);
        }
    }

    #[test]
    fn the_soft_edge_fades_to_nothing_at_the_surface_by_shape() {
        let soft = |shape, edge| VolumeParams {
            shape,
            edge,
            ..VolumeParams::default()
        };
        let sphere = soft(VolumeShape::Sphere, 0.5);
        assert!(sphere.is_heterogeneous());
        // Full inside the core, half way down the ramp at 0.75, nothing at the surface.
        assert_eq!(sphere.factor([0.4, 0.0, 0.0], 1.0), 1.0);
        assert!((sphere.factor([0.0, 0.75, 0.0], 1.0) - 0.5).abs() < 1e-6);
        assert_eq!(sphere.factor([0.0, 0.0, 1.0], 1.0), 0.0);
        assert_eq!(sphere.factor([0.6, 0.6, 0.6], 1.0), 0.0); // 1.04 from the centre
        // A box is measured by its largest coordinate: a corner is as far as a face.
        let cube = soft(VolumeShape::Box, 0.5);
        assert_eq!(cube.factor([0.5, 0.5, 0.5], 1.0), 1.0);
        assert!((cube.factor([0.75, 0.2, -0.1], 1.0) - 0.5).abs() < 1e-6);
        assert_eq!(cube.factor([0.2, -1.0, 0.0], 1.0), 0.0);
        // The whole radius fades from the centre when the edge is 1.
        let all = soft(VolumeShape::Sphere, 1.0);
        assert!((all.factor([0.5, 0.0, 0.0], 1.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn the_noise_follows_the_volume_and_is_cut_to_its_bounds() {
        let v = VolumeParams {
            noise: FogNoise {
                amount: 1.0,
                scale: 4.0,
                octaves: 3,
                seed: 2,
            },
            ..VolumeParams::default()
        };
        assert!(v.is_heterogeneous());
        let values: Vec<f32> = (0..300)
            .map(|i| {
                let t = f64::from(i) * 0.0031;
                v.factor([t, 0.4 - t, 0.2 * t], 10.0)
            })
            .collect();
        assert!(
            values
                .iter()
                .all(|f| (0.0..=v.noise.max_factor()).contains(f))
        );
        // Local coordinates times the size are the world ones the noise is defined on.
        let at = [0.3, -0.2, 0.6];
        assert_eq!(v.factor(at, 10.0), v.noise.factor(at.map(|c| c * 10.0)));
    }
}
