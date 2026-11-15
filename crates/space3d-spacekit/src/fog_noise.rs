//! Patchy haze: a noise that multiplies the fog's density. The path tracer samples it along every
//! ray (`shaders/pathtrace_fog.wgsl` mirrors [`FogNoise::factor`]) and the viewport's fog pass
//! marches the ray (`shaders/fog.wgsl`, same mirror); it is part of the
//! [`crate::FogParams`], so the editor, the project file and the undo stack carry it.

use crate::sky::value_noise;

/// Most octaves of the density noise (the viewport's sky noise has five).
pub const MAX_NOISE_OCTAVES: u32 = 5;
/// Largest size of a noise cell, in world units.
pub const MAX_NOISE_SCALE: f32 = 1e6;
/// Slope of the density around its mean: with `amount` 1 the haze has gaps (clouds) where the
/// noise is in its lower quarter and is three times as dense at its peaks.
const NOISE_GAIN: f32 = 4.0;

/// Patchy haze: the fog's density, `sigma(y)` of [`crate::FogParams`], multiplied by a 3D noise
/// of the position (the same `fbm` value noise as the sky). The noise factor is `1` on average at
/// `amount` up to a quarter, then the gaps clip at 0 and the haze thickens a little: `visibility`
/// stays the density of the *unmodulated* fog. `amount` 0 (the default) is the plain fog, bit for
/// bit. An invalid setting is ignored by the tracer, like an invalid fog.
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
            && self.scale <= MAX_NOISE_SCALE
            && (1..=MAX_NOISE_OCTAVES).contains(&self.octaves)
    }

    /// Whether it changes the fog at all.
    pub fn is_active(&self) -> bool {
        self.is_valid() && self.amount > 0.0
    }

    /// Upper bound of [`Self::factor`]: the density of the majorant the shader samples with.
    pub fn max_factor(&self) -> f32 {
        1.0 + 0.5 * NOISE_GAIN * self.amount
    }

    /// Where the pattern starts for this seed (in cells): three numbers in `0..4096`.
    pub fn offset(&self) -> [f64; 3] {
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
    pub fn factor(&self, at: [f64; 3]) -> f32 {
        if !self.is_active() {
            return 1.0;
        }
        let (o, scale) = (self.offset(), f64::from(self.scale));
        let q: [f32; 3] = std::array::from_fn(|i| (at[i] / scale + o[i]) as f32);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_valid_and_does_nothing() {
        let n = FogNoise::default();
        assert!(n.is_valid() && !n.is_active());
        assert_eq!(n.factor([1.0, 2.0, 3.0]), 1.0);
    }

    #[test]
    fn out_of_range_settings_are_invalid() {
        let bad = |f: fn(&mut FogNoise)| {
            let mut n = FogNoise::default();
            f(&mut n);
            !n.is_valid()
        };
        assert!(bad(|n| n.amount = 1.5));
        assert!(bad(|n| n.amount = f32::NAN));
        assert!(bad(|n| n.scale = 0.0));
        assert!(bad(|n| n.scale = 2e6));
        assert!(bad(|n| n.octaves = 0));
        assert!(bad(|n| n.octaves = MAX_NOISE_OCTAVES + 1));
    }

    fn noisy(amount: f32) -> FogNoise {
        FogNoise {
            amount,
            ..FogNoise::default()
        }
    }

    #[test]
    fn the_noise_factor_is_bounded_deterministic_and_varies() {
        let at = |i: f64| [i * 7.3, i * 1.7 - 20.0, i * -3.1];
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
}
