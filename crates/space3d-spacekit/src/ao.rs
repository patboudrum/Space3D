//! Ambient occlusion of the real-time viewport: the parameters of the screen-space pass that
//! darkens creases and contact points, and the maths the renderer and the tests share.

use thiserror::Error;

/// Quality levels: how many directions (and steps along each) the pass samples per pixel.
pub const AO_QUALITIES: std::ops::RangeInclusive<u32> = 1..=3;
/// Largest explicit radius, in scene units.
pub const MAX_AO_RADIUS: f32 = 1e6;
/// Largest intensity (the exponent applied to the visibility).
pub const MAX_AO_INTENSITY: f32 = 4.0;
/// With an automatic radius, occluders count up to this share of the camera's orbit distance.
pub const AUTO_AO_RADIUS_FACTOR: f64 = 0.1;

/// Why an [`AoParams`] was refused.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AoError {
    /// A number is NaN, infinite or outside its range (the field name is given).
    #[error("ambient occlusion parameter `{0}` is out of range")]
    OutOfRange(&'static str),
}

/// The ambient occlusion of a scene: plain data, edited through an undo-able command.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AoParams {
    /// Occlusion on. Off, the picture is exactly the one without it.
    pub enabled: bool,
    /// How far from a surface an occluder still counts, in scene units; `0` = automatic (a share
    /// of the camera's orbit distance, so it follows the zoom), else `0.001..=1e6`.
    pub radius: f32,
    /// Darkness of the effect, `0..=4` (the visibility is raised to this power; 1 = natural).
    pub intensity: f32,
    /// Samples per pixel, `1..=3` (more = smoother, slower).
    pub quality: u32,
}

impl Default for AoParams {
    /// Off; automatic radius, natural intensity, medium quality.
    fn default() -> Self {
        Self {
            enabled: false,
            radius: 0.0,
            intensity: 1.0,
            quality: 2,
        }
    }
}

impl AoParams {
    /// Checks every number: finite and inside its documented range.
    pub fn validate(&self) -> Result<(), AoError> {
        let in_range = |v: f32, (lo, hi): (f32, f32)| v.is_finite() && (lo..=hi).contains(&v);
        let checks = [
            (
                "radius",
                self.radius == 0.0 || in_range(self.radius, (0.001, MAX_AO_RADIUS)),
            ),
            (
                "intensity",
                in_range(self.intensity, (0.0, MAX_AO_INTENSITY)),
            ),
            ("quality", AO_QUALITIES.contains(&self.quality)),
        ];
        match checks.iter().find(|(_, ok)| !ok) {
            Some((name, _)) => Err(AoError::OutOfRange(name)),
            None => Ok(()),
        }
    }

    /// The radius for a camera orbiting at `orbit_distance`.
    pub fn reach(&self, orbit_distance: f64) -> f64 {
        if self.radius > 0.0 {
            f64::from(self.radius)
        } else {
            orbit_distance * AUTO_AO_RADIUS_FACTOR
        }
    }
}
