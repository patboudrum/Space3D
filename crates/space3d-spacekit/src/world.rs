//! The world: the starfield and nebula that surround the scene and light it.

use thiserror::Error;

/// Why a [`WorldParams`] was refused.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WorldError {
    /// A number is NaN, infinite or outside its range (the field name is given).
    #[error("world parameter `{0}` is out of range")]
    OutOfRange(&'static str),
}

/// Everything that defines the sky of a scene. Plain data: the editor changes it through an
/// undo-able command and the renderer turns it into a shader.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldParams {
    /// Seed of the stars and the nebula layout.
    pub seed: u64,
    /// Share of the sky cells that hold a star, `0..=1`.
    pub star_density: f32,
    /// Star brightness multiplier, `0..=4`.
    pub star_brightness: f32,
    /// How much of the sky the nebula covers and how bright it is, `0..=1`.
    pub nebula_amount: f32,
    /// Size of the nebula features (higher = smaller clouds), `0.5..=6`.
    pub nebula_scale: f32,
    /// Brightness of the dense nebula cores, `0..=2`.
    pub nebula_glow: f32,
    /// Three linear RGB colours (each `0..=1`) the nebula blends between.
    pub palette: [[f32; 3]; 3],
    /// How strongly the sky lights the scene, `0..=2` (1 = as bright as it looks).
    pub light_intensity: f32,
}

impl Default for WorldParams {
    fn default() -> Self {
        Self {
            seed: 1,
            star_density: 0.35,
            star_brightness: 1.0,
            nebula_amount: 0.55,
            nebula_scale: 2.0,
            nebula_glow: 0.6,
            palette: [[0.10, 0.20, 0.65], [0.55, 0.12, 0.60], [0.95, 0.45, 0.20]],
            light_intensity: 1.0,
        }
    }
}

/// `SplitMix64` step: a good 64-bit mixer, fully portable (wrapping integer arithmetic only).
pub(crate) fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A uniform number in `[0, 1)` from the next draw.
pub(crate) fn unit(state: &mut u64) -> f32 {
    (splitmix(state) >> 40) as f32 / (1u64 << 24) as f32
}

/// Hue (`0..1`) with fixed saturation and value, as linear-ish RGB.
fn hsv(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h = h.rem_euclid(1.0) * 6.0;
    let channel = |n: f32| {
        let k = (n + h).rem_euclid(6.0);
        v * (1.0 - s * k.min(4.0 - k).clamp(0.0, 1.0))
    };
    [channel(5.0), channel(3.0), channel(1.0)]
}

impl WorldParams {
    /// Checks every number: finite and inside its documented range.
    pub fn validate(&self) -> Result<(), WorldError> {
        let in_range = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
        let checks = [
            ("star_density", in_range(self.star_density, 0.0, 1.0)),
            ("star_brightness", in_range(self.star_brightness, 0.0, 4.0)),
            ("nebula_amount", in_range(self.nebula_amount, 0.0, 1.0)),
            ("nebula_scale", in_range(self.nebula_scale, 0.5, 6.0)),
            ("nebula_glow", in_range(self.nebula_glow, 0.0, 2.0)),
            ("light_intensity", in_range(self.light_intensity, 0.0, 2.0)),
            (
                "palette",
                self.palette
                    .iter()
                    .flatten()
                    .all(|&c| in_range(c, 0.0, 1.0)),
            ),
        ];
        match checks.iter().find(|(_, ok)| !ok) {
            Some((name, _)) => Err(WorldError::OutOfRange(name)),
            None => Ok(()),
        }
    }

    /// A new sky: next seed and a new palette (an analogous pair plus a complementary accent),
    /// keeping every other setting. Deterministic in `self.seed`.
    pub fn reroll(&self) -> Self {
        let mut state = self.seed ^ 0xA5A5_5A5A_1234_5678;
        let seed = splitmix(&mut state);
        let base = unit(&mut state);
        let spread = 0.06 + 0.12 * unit(&mut state);
        Self {
            seed,
            palette: [
                hsv(base, 0.85, 0.65),
                hsv(base + spread, 0.75, 0.7),
                hsv(base + 0.5, 0.7, 0.95),
            ],
            ..*self
        }
    }

    /// Offset added to the sky direction before the noise, derived from the seed. Each part is
    /// in `[0, 64)`, small enough for `f32` to keep the noise detail.
    pub fn seed_offset(&self) -> [f32; 3] {
        let mut state = self.seed;
        [0; 3].map(|_| 64.0 * unit(&mut state))
    }
}
