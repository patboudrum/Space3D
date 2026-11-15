//! The fog as the shader reads it: a participating medium whose density falls off exponentially
//! with height (the viewport's [`FogParams`]), traced for real (`shaders/pathtrace_fog.wgsl`).

use glam::DVec3;
use space3d_spacekit::{FogParams, value_noise};

use crate::scene::PtCamera;

/// Most octaves of the density noise (the viewport's sky noise has five).
pub const MAX_NOISE_OCTAVES: u32 = 5;
/// Slope of the density around its mean: with `amount` 1 the haze has gaps (clouds) where the
/// noise is in its lower quarter and is three times as dense at its peaks.
const NOISE_GAIN: f32 = 4.0;

/// Henyey-Greenstein asymmetry for a `glow` of 1; the viewport's glow term uses a fixed 0.55.
const ANISOTROPY_PER_GLOW: f32 = 0.45;
/// Most asymmetric phase function (a strictly forward one cannot be sampled).
const MAX_ANISOTROPY: f32 = 0.9;

/// Asymmetry `g` of the Henyey-Greenstein phase function for a fog's `glow`: 0 scatters evenly
/// in every direction, towards 1 the haze throws its light on along the ray (a halo around the
/// sun). The path tracer has no separate glow term: this *is* the glow.
pub(crate) fn anisotropy(glow: f32) -> f32 {
    (glow * ANISOTROPY_PER_GLOW).clamp(0.0, MAX_ANISOTROPY)
}

/// Patchy haze: the fog's density, `sigma(y)` of [`FogParams`], multiplied by a 3D noise of the
/// position (the same `fbm` value noise as the sky). The noise factor is `1` on average at
/// `amount` up to a quarter, then the gaps clip at 0 and the haze thickens a little: `visibility`
/// stays the density of the *unmodulated* fog. `amount` 0 (the default) is the plain fog, bit for
/// bit. An invalid setting is ignored, like an invalid fog.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FogNoise {
    /// Depth of the modulation, `0..=1`: 0 = uniform haze, 1 = clouds with clear gaps.
    pub amount: f32,
    /// Size of a noise cell in world units, `> 0`: the size of the largest patches is a few cells.
    pub scale: f32,
    /// Detail: layers of noise, each twice as fine, `1..=5`.
    pub octaves: u32,
    /// Any number: another pattern.
    pub seed: u32,
}

impl Default for FogNoise {
    /// No noise; a pattern of 40-unit patches, four octaves, for when `amount` is raised.
    fn default() -> Self {
        Self {
            amount: 0.0,
            scale: 40.0,
            octaves: 4,
            seed: 0,
        }
    }
}

impl FogNoise {
    /// Whether the numbers are inside their documented ranges.
    pub fn is_valid(&self) -> bool {
        (0.0..=1.0).contains(&self.amount)
            && self.scale.is_finite()
            && self.scale > 0.0
            && (1..=MAX_NOISE_OCTAVES).contains(&self.octaves)
    }

    /// Whether it changes the fog at all.
    pub(crate) fn is_active(&self) -> bool {
        self.is_valid() && self.amount > 0.0
    }

    /// Upper bound of [`Self::factor`]: the density of the majorant the shader samples with.
    pub fn max_factor(&self) -> f32 {
        1.0 + 0.5 * NOISE_GAIN * self.amount
    }

    /// Where the pattern starts for this seed (in cells): three numbers in `0..4096`.
    fn offset(&self) -> [f64; 3] {
        let mut z = u64::from(self.seed).wrapping_add(0x9E37_79B9_7F4A_7C15);
        [(); 3].map(|()| {
            z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut h = z;
            h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((h ^ (h >> 31)) % 4096) as f64
        })
    }

    /// Reference implementation (the shader mirrors it): the density factor at a world position,
    /// in `0..=max_factor()`. 1 where the noise is at its middle value.
    pub fn factor(&self, at: DVec3) -> f32 {
        if !self.is_active() {
            return 1.0;
        }
        let o = self.offset();
        let q = [
            (at.x / f64::from(self.scale) + o[0]) as f32,
            (at.y / f64::from(self.scale) + o[1]) as f32,
            (at.z / f64::from(self.scale) + o[2]) as f32,
        ];
        let (mut sum, mut amp, mut freq, mut norm) = (0.0, 0.5, 1.0f32, 0.0);
        for _ in 0..self.octaves {
            sum += amp * value_noise(q.map(|c| c * freq));
            norm += amp;
            amp *= 0.5;
            freq *= 2.03;
        }
        (1.0 + NOISE_GAIN * self.amount * (sum / norm - 0.5)).clamp(0.0, self.max_factor())
    }
}

/// Two `vec4` for the density noise (`fog2`, `fog3` in `Params`): `fog2` = amount (0 = none),
/// 1 / scale, octaves, the largest factor; `fog3` = the noise coordinates of the camera, so that
/// a camera-relative position `x` samples the noise at `x / scale + fog3.xyz`.
pub(crate) fn noise_params(noise: &FogNoise, fog: &FogParams, camera: &PtCamera) -> [f32; 8] {
    if !noise.is_active() || !fog.enabled || fog.validate().is_err() || !camera.eye.is_finite() {
        return [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];
    }
    let (scale, o) = (f64::from(noise.scale), noise.offset());
    let at = |i: usize| (camera.eye[i] / scale + o[i]) as f32;
    [
        noise.amount,
        1.0 / noise.scale,
        noise.octaves as f32,
        noise.max_factor(),
        at(0),
        at(1),
        at(2),
        0.0,
    ]
}

/// Two `vec4` (see `Params` in `pathtrace.wgsl`): `fog0` = scattering albedo (the fog's colour)
/// and anisotropy, `fog1` = density at the eye's altitude, 1 / height, share of the sky the fog
/// covers, on / off. Everything is zero when the fog is off or invalid.
pub(crate) fn params(fog: &FogParams, camera: &PtCamera) -> [f32; 8] {
    if !fog.enabled || fog.validate().is_err() || !camera.eye.is_finite() {
        return [0.0; 8];
    }
    let [r, g, b] = fog.color;
    let density = fog.density_at(camera.eye.y) as f32;
    [
        r,
        g,
        b,
        anisotropy(fog.glow),
        density,
        1.0 / fog.height,
        fog.sky,
        1.0,
    ]
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::*;

    fn camera(y: f64) -> PtCamera {
        PtCamera::look_at(DVec3::new(5.0, y, 5.0), DVec3::ZERO, DVec3::Y, 1.0)
    }

    #[test]
    fn a_fog_that_is_off_or_invalid_sends_nothing() {
        let mut fog = FogParams::default();
        assert_eq!(params(&fog, &camera(0.0)), [0.0; 8]);
        fog.enabled = true;
        fog.visibility = f32::NAN;
        assert_eq!(params(&fog, &camera(0.0)), [0.0; 8]);
    }

    #[test]
    fn the_density_is_taken_at_the_eye_and_the_phase_follows_the_glow() {
        let fog = FogParams {
            enabled: true,
            color: [0.1, 0.2, 0.3],
            visibility: 100.0,
            height: 10.0,
            base: 0.0,
            glow: 1.0,
            sky: 0.5,
            rays: 0.0,
        };
        let at_base = params(&fog, &camera(0.0));
        assert!((at_base[4] - (3.912_023 / 100.0)).abs() < 1e-5);
        let high = params(&fog, &camera(10.0));
        assert!((high[4] / at_base[4] - (-1.0f32).exp()).abs() < 1e-4);
        assert_eq!(&high[..4], &[0.1, 0.2, 0.3, 0.45]);
        assert_eq!(&high[5..], &[0.1, 0.5, 1.0]);
        assert_eq!(anisotropy(2.0), 0.9);
        assert_eq!(anisotropy(0.0), 0.0);
    }

    fn noisy(amount: f32) -> FogNoise {
        FogNoise {
            amount,
            ..FogNoise::default()
        }
    }

    #[test]
    fn the_noise_factor_is_bounded_deterministic_and_one_when_off() {
        let at = |i: f64| DVec3::new(i * 7.3, i * 1.7 - 20.0, i * -3.1);
        assert_eq!(FogNoise::default().factor(at(3.0)), 1.0);
        for amount in [0.2, 0.5, 1.0] {
            let n = noisy(amount);
            let values: Vec<f32> = (0..400).map(|i| n.factor(at(f64::from(i)))).collect();
            assert!(values.iter().all(|v| (0.0..=n.max_factor()).contains(v)));
            let mean = values.iter().sum::<f32>() / values.len() as f32;
            assert!((0.8..=1.25).contains(&mean), "{amount}: mean {mean}");
            let spread = values.iter().map(|v| (v - mean).abs()).sum::<f32>() / 400.0;
            assert!(spread > 0.1 * amount, "{amount}: spread {spread}");
            assert_eq!(values[7], n.factor(at(7.0)));
        }
        let other = FogNoise {
            seed: 1,
            ..noisy(1.0)
        };
        assert_ne!(other.factor(at(5.0)), noisy(1.0).factor(at(5.0)));
    }

    #[test]
    fn the_noise_sends_nothing_when_it_is_off_or_invalid() {
        let mut fog = FogParams {
            enabled: true,
            ..FogParams::default()
        };
        let off = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];
        assert_eq!(noise_params(&noisy(0.0), &fog, &camera(0.0)), off);
        let too_deep = noise_params(&noisy(2.0), &fog, &camera(0.0));
        assert_eq!(too_deep, off);
        let bad = FogNoise {
            octaves: 6,
            ..noisy(0.5)
        };
        assert_eq!(noise_params(&bad, &fog, &camera(0.0)), off);
        let on = noise_params(&noisy(0.5), &fog, &camera(3.0));
        assert_eq!(&on[..4], &[0.5, 1.0 / 40.0, 4.0, 2.0]);
        fog.enabled = false;
        assert_eq!(noise_params(&noisy(0.5), &fog, &camera(0.0)), off);
    }
}
