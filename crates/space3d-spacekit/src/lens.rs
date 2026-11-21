//! The camera's lens: focal length, aperture and focus, and the blur they cause.
//!
//! Real optics with a 36 x 24 mm sensor (24 mm is the sensor height, which sets the *vertical*
//! field of view). One scene unit is one metre. The depth-of-field pass of the renderer mirrors
//! [`LensParams::coc_radius_px`], so tests can say how blurred a point at a given distance is.

use thiserror::Error;

/// Height of the sensor, in millimetres.
pub const SENSOR_HEIGHT_MM: f64 = 24.0;
/// Shortest and longest focal length, in millimetres.
pub const FOCAL_RANGE: (f32, f32) = (10.0, 400.0);
/// Widest and narrowest aperture (f-numbers).
pub const F_STOP_RANGE: (f32, f32) = (0.7, 32.0);
/// Closest and farthest focus distance, in scene units.
pub const FOCUS_RANGE: (f64, f64) = (1e-3, 1e12);
/// Largest blur radius the depth-of-field pass draws, in pixels.
pub const MAX_COC_PIXELS: f32 = 24.0;

/// Why a [`LensParams`] was refused.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LensError {
    /// A number is NaN, infinite or outside its range (the field name is given).
    #[error("lens parameter `{0}` is out of range")]
    OutOfRange(&'static str),
}

/// The lens of the scene's camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LensParams {
    /// Focal length in millimetres, `10..=400`.
    pub focal_mm: f32,
    /// Aperture as an f-number, `0.7..=32` (smaller = more blur).
    pub f_stop: f32,
    /// Focus distance in scene units, used when `auto_focus` is off.
    pub focus_distance: f64,
    /// Focus on what the camera orbits (the distance to its target).
    pub auto_focus: bool,
    /// Blur what is out of focus.
    pub dof: bool,
}

impl Default for LensParams {
    /// A 29 mm lens (about the viewport's former 45 degrees), depth of field off.
    fn default() -> Self {
        Self {
            focal_mm: 29.0,
            f_stop: 2.8,
            focus_distance: 7.0,
            auto_focus: true,
            dof: false,
        }
    }
}

impl LensParams {
    /// Checks every number: finite and inside its range.
    pub fn validate(&self) -> Result<(), LensError> {
        let checks = [
            (
                "focal_mm",
                self.focal_mm.is_finite()
                    && (FOCAL_RANGE.0..=FOCAL_RANGE.1).contains(&self.focal_mm),
            ),
            (
                "f_stop",
                self.f_stop.is_finite() && (F_STOP_RANGE.0..=F_STOP_RANGE.1).contains(&self.f_stop),
            ),
            (
                "focus_distance",
                self.focus_distance.is_finite()
                    && (FOCUS_RANGE.0..=FOCUS_RANGE.1).contains(&self.focus_distance),
            ),
        ];
        match checks.into_iter().find(|(_, ok)| !ok) {
            Some((name, _)) => Err(LensError::OutOfRange(name)),
            None => Ok(()),
        }
    }

    /// Vertical field of view in radians.
    pub fn fov_y(&self) -> f64 {
        2.0 * (SENSOR_HEIGHT_MM / (2.0 * f64::from(self.focal_mm))).atan()
    }

    /// The focal length (mm, kept inside [`FOCAL_RANGE`]) whose vertical field of view is
    /// `fov_y` radians; `None` if `fov_y` is not a finite angle strictly between 0 and pi.
    pub fn focal_for_fov_y(fov_y: f64) -> Option<f32> {
        if !(fov_y.is_finite() && fov_y > 0.0 && fov_y < std::f64::consts::PI) {
            return None;
        }
        let focal = SENSOR_HEIGHT_MM / (2.0 * (fov_y * 0.5).tan());
        Some((focal as f32).clamp(FOCAL_RANGE.0, FOCAL_RANGE.1))
    }

    /// Distance that is in focus when the camera is `orbit_distance` from its target.
    pub fn focus_at(&self, orbit_distance: f64) -> f64 {
        let d = if self.auto_focus {
            orbit_distance
        } else {
            self.focus_distance
        };
        d.clamp(FOCUS_RANGE.0, FOCUS_RANGE.1)
    }

    /// Blur radius, in pixels, of something infinitely far away when focused at `focus`: the
    /// largest the blur can get behind the focus plane. `image_height_px` is the picture height.
    pub fn coc_radius_far_px(&self, focus: f64, image_height_px: f32) -> f32 {
        let f = f64::from(self.focal_mm) / 1000.0;
        let gap = (focus - f).max(0.1 * f);
        let diameter_m = f * f / (f64::from(self.f_stop) * gap);
        let px_per_m = f64::from(image_height_px) / (SENSOR_HEIGHT_MM / 1000.0);
        (0.5 * diameter_m * px_per_m) as f32
    }

    /// Blur radius in pixels (`0..=`[`MAX_COC_PIXELS`]) of a point `depth` units in front of the
    /// camera (along its axis) when focused at `focus`: the thin-lens circle of confusion.
    pub fn coc_radius_px(&self, depth: f64, focus: f64, image_height_px: f32) -> f32 {
        if !self.dof || depth <= 0.0 {
            return 0.0;
        }
        let far = f64::from(self.coc_radius_far_px(focus, image_height_px));
        ((far * (depth - focus).abs() / depth) as f32).min(MAX_COC_PIXELS)
    }
}
