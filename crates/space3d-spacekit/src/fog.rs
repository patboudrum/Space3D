//! Fog: a haze whose density falls off exponentially with height, so it pools near the ground and
//! thins out above it. One scene unit is one metre.
//!
//! The density at altitude `y` is `sigma0 * exp(-(y - base) / height)` with `sigma0 = ln(50) /
//! visibility` (so a horizontal ray at the base altitude loses 98 % of its light over
//! `visibility`). The light that survives a ray is `exp(-optical_depth)`; for a straight ray the
//! optical depth has a closed form, [`FogParams::optical_depth`], which the fog pass of the
//! renderer (`shaders/fog.wgsl`) mirrors, so tests can say how foggy a point at a given distance
//! must look.

use thiserror::Error;

use crate::fog_noise::FogNoise;

/// Shortest and longest visibility distance, in scene units.
pub const VISIBILITY_RANGE: (f32, f32) = (0.1, 1e9);
/// Smallest and largest scale height, in scene units.
pub const FOG_HEIGHT_RANGE: (f32, f32) = (0.1, 1e9);
/// Lowest and highest altitude of the fog's base, in scene units.
pub const FOG_BASE_RANGE: (f32, f32) = (-1e9, 1e9);
/// Strongest sun glow in the fog.
pub const MAX_FOG_GLOW: f32 = 2.0;
/// Opacity that `visibility` stands for: `ln(50)` is where 98 % of the light is gone.
const VISIBILITY_DEPTH: f64 = 3.912_023;
/// Exponents beyond this are clamped, so a camera far above or below the fog never overflows.
const MAX_EXPONENT: f64 = 60.0;

/// Why a [`FogParams`] was refused.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum FogError {
    /// A number is NaN, infinite or outside its range (the field name is given).
    #[error("fog parameter `{0}` is out of range")]
    OutOfRange(&'static str),
}

/// The fog of a scene. Plain data: the editor changes it through an undo-able command and the
/// renderer blends it over the finished image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FogParams {
    /// Fog on. Off, the picture is exactly the one without fog.
    pub enabled: bool,
    /// Linear RGB colour of the haze, each `0..=1`.
    pub color: [f32; 3],
    /// Distance at which a horizontal ray at the base altitude is 98 % obscured, `0.1..=1e9`.
    pub visibility: f32,
    /// Scale height: the density falls by a factor `e` every `height` units above the base.
    pub height: f32,
    /// Altitude (world `y`) where the fog has its full density.
    pub base: f32,
    /// How much the fog glows towards the sky's key light, `0..=2` (0 = a plain haze).
    pub glow: f32,
    /// How much of the fog covers the sky, `0..=1` (0 = a clear sky behind the haze).
    pub sky: f32,
    /// How much of the glow is blocked by shadows, `0..=1`: 0 = the glow lights the whole haze
    /// (no light shafts), 1 = only the haze the key light actually reaches glows, so a gap in
    /// the shadows draws a shaft. Needs the shadows of the key light and some glow.
    pub rays: f32,
    /// Patchy density (clouds and gaps in the haze). The path tracer samples it along every ray;
    /// the viewport marches the ray in 20 segments (`shaders/fog.wgsl`); off by default.
    pub noise: FogNoise,
}

impl Default for FogParams {
    /// A pale blue haze, off. Visible from about 150 units, thickest near the ground.
    fn default() -> Self {
        Self {
            enabled: false,
            color: [0.55, 0.65, 0.80],
            visibility: 150.0,
            height: 25.0,
            base: 0.0,
            glow: 0.5,
            sky: 1.0,
            rays: 0.0,
            noise: FogNoise::default(),
        }
    }
}

impl FogParams {
    /// Checks every number: finite and inside its documented range.
    pub fn validate(&self) -> Result<(), FogError> {
        let in_range = |v: f32, (lo, hi): (f32, f32)| v.is_finite() && (lo..=hi).contains(&v);
        let checks = [
            ("color", self.color.iter().all(|&c| in_range(c, (0.0, 1.0)))),
            ("visibility", in_range(self.visibility, VISIBILITY_RANGE)),
            ("height", in_range(self.height, FOG_HEIGHT_RANGE)),
            ("base", in_range(self.base, FOG_BASE_RANGE)),
            ("glow", in_range(self.glow, (0.0, MAX_FOG_GLOW))),
            ("sky", in_range(self.sky, (0.0, 1.0))),
            ("rays", in_range(self.rays, (0.0, 1.0))),
            ("noise", self.noise.is_valid()),
        ];
        match checks.iter().find(|(_, ok)| !ok) {
            Some((name, _)) => Err(FogError::OutOfRange(name)),
            None => Ok(()),
        }
    }

    /// Density at the fog's base altitude, per unit of distance.
    pub fn base_density(&self) -> f64 {
        VISIBILITY_DEPTH / f64::from(self.visibility)
    }

    /// Density per unit of distance at the camera's altitude `eye_y` (what the shader gets, so
    /// it never has to subtract two huge `f32` altitudes).
    pub fn density_at(&self, eye_y: f64) -> f64 {
        let x = (-(eye_y - f64::from(self.base)) / f64::from(self.height)).min(MAX_EXPONENT);
        self.base_density() * x.exp()
    }

    /// Optical depth along a straight ray that starts at altitude `eye_y`, climbs by `dir_y`
    /// per unit of length (`-1..=1`) and is `distance` units long: the integral of the density.
    /// Infinite when the ray never leaves the fog.
    pub fn optical_depth(&self, eye_y: f64, dir_y: f64, distance: f64) -> f64 {
        if !self.enabled || distance <= 0.0 {
            return 0.0;
        }
        let start = self.density_at(eye_y);
        let k = dir_y / f64::from(self.height);
        let x = if k == 0.0 {
            0.0
        } else {
            (k * distance).clamp(-MAX_EXPONENT, MAX_EXPONENT)
        };
        if x.abs() < 1e-3 {
            return start * distance * (1.0 - 0.5 * x);
        }
        start * (1.0 - (-x).exp()) / k
    }

    /// Share of the light that survives the ray (see [`Self::optical_depth`]): 1 = clear, 0 =
    /// hidden by the fog.
    pub fn transmittance(&self, eye_y: f64, dir_y: f64, distance: f64) -> f64 {
        (-self.optical_depth(eye_y, dir_y, distance)).exp()
    }
}
