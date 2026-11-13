//! Shadows of the key light: how the real-time viewport draws them (cascaded shadow maps) and
//! the maths that cuts the view into cascades, which the renderer and the tests share.
//!
//! The camera's view is cut into up to [`MAX_CASCADES`] slices by distance; each slice gets its
//! own shadow map, so shadows are sharp near the camera and still cover the far scene.

use thiserror::Error;

/// Most cascades a scene can use.
pub const MAX_CASCADES: usize = 4;
/// Sizes of one shadow map side, in texels.
pub const SHADOW_RESOLUTIONS: [u32; 4] = [512, 1024, 2048, 4096];
/// Largest explicit shadow distance, in scene units.
pub const MAX_SHADOW_DISTANCE: f32 = 1e9;
/// Largest depth bias, in shadow-map texels.
pub const MAX_SHADOW_BIAS: f32 = 4.0;
/// With an automatic distance, shadows reach this many times the camera's orbit distance.
pub const AUTO_DISTANCE_FACTOR: f64 = 8.0;
/// Weight of the logarithmic scheme in [`cascade_splits`] (the rest is uniform).
const SPLIT_LAMBDA: f64 = 0.75;

/// Why a [`ShadowParams`] was refused.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ShadowError {
    /// A number is NaN, infinite or outside its range (the field name is given).
    #[error("shadow parameter `{0}` is out of range")]
    OutOfRange(&'static str),
}

/// The shadows of a scene: plain data, edited through an undo-able command.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowParams {
    /// Shadows on. Off, the picture is exactly the one without shadows.
    pub enabled: bool,
    /// Side of one shadow map, one of [`SHADOW_RESOLUTIONS`].
    pub resolution: u32,
    /// Number of cascades, `1..=4`.
    pub cascades: u32,
    /// How far from the camera shadows are drawn, in scene units; `0` = automatic (a multiple of
    /// the camera's orbit distance, so shadows follow the zoom), else `0.1..=1e9`.
    pub distance: f32,
    /// How dark the shadow is, `0..=1` (1 = the key light is fully blocked).
    pub strength: f32,
    /// Softness of the edge, `0..=1` (0 = hard).
    pub softness: f32,
    /// Offset against self-shadowing ("acne"), in shadow-map texels, `0..=4`.
    pub bias: f32,
}

impl Default for ShadowParams {
    /// Off; four cascades of 2048 texels, automatic distance, full strength.
    fn default() -> Self {
        Self {
            enabled: false,
            resolution: 2048,
            cascades: 4,
            distance: 0.0,
            strength: 1.0,
            softness: 0.5,
            bias: 1.0,
        }
    }
}

impl ShadowParams {
    /// Checks every number: finite and inside its documented range.
    pub fn validate(&self) -> Result<(), ShadowError> {
        let in_range = |v: f32, (lo, hi): (f32, f32)| v.is_finite() && (lo..=hi).contains(&v);
        let checks = [
            ("resolution", SHADOW_RESOLUTIONS.contains(&self.resolution)),
            (
                "cascades",
                (1..=MAX_CASCADES as u32).contains(&self.cascades),
            ),
            (
                "distance",
                self.distance == 0.0 || in_range(self.distance, (0.1, MAX_SHADOW_DISTANCE)),
            ),
            ("strength", in_range(self.strength, (0.0, 1.0))),
            ("softness", in_range(self.softness, (0.0, 1.0))),
            ("bias", in_range(self.bias, (0.0, MAX_SHADOW_BIAS))),
        ];
        match checks.iter().find(|(_, ok)| !ok) {
            Some((name, _)) => Err(ShadowError::OutOfRange(name)),
            None => Ok(()),
        }
    }

    /// How far from the eye shadows reach for a camera orbiting at `orbit_distance`.
    pub fn reach(&self, orbit_distance: f64) -> f64 {
        if self.distance > 0.0 {
            f64::from(self.distance)
        } else {
            orbit_distance * AUTO_DISTANCE_FACTOR
        }
    }
}

/// Far edges of the cascades that cut the depth range `near..far` into `count` slices: the
/// "practical split scheme" (a blend of logarithmic and uniform), so near slices are fine and far
/// ones wide. Entries past `count` repeat `far`; the last used one is exactly `far`.
pub fn cascade_splits(near: f64, far: f64, count: u32) -> [f64; MAX_CASCADES] {
    let count = count.clamp(1, MAX_CASCADES as u32);
    let near = near.max(1e-9);
    let far = far.max(near * 1.000_001);
    let mut splits = [far; MAX_CASCADES];
    for (i, split) in splits.iter_mut().enumerate().take(count as usize - 1) {
        let t = (i + 1) as f64 / f64::from(count);
        let log = near * (far / near).powf(t);
        let uniform = near + (far - near) * t;
        *split = SPLIT_LAMBDA * log + (1.0 - SPLIT_LAMBDA) * uniform;
    }
    splits
}
