//! Stars: their parameters, the colour of their light and the CPU reference of their lens flare.
//!
//! A star is a glowing sphere (`shaders/star.wgsl`); its lens flare — glow, diffraction spikes,
//! a halo ring and "ghosts" strung along the line through the middle of the screen — is drawn in
//! screen space. The ghost placement is a closed-form function of the seed ([`flare_ghosts`]) that
//! the shader mirrors, so tests can say where on the screen a ghost must appear.

use thiserror::Error;

use crate::world::unit;

/// Most ghosts one star can have.
pub const MAX_GHOSTS: u32 = 8;
/// Most spike lines (each one is two opposite arms) one star can have.
pub const MAX_STREAKS: u32 = 4;
/// Coldest and hottest temperature, in kelvins.
pub const TEMPERATURE_RANGE: (f32, f32) = (1500.0, 40000.0);

/// Why a [`StarParams`] was refused.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum StarError {
    /// A number is NaN, infinite or outside its range (the field name is given).
    #[error("star parameter `{0}` is out of range")]
    OutOfRange(&'static str),
}

/// Ready-made stars the editor offers (a star is not stored with its kind: only the settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum StarKind {
    /// A yellow-white star, like ours.
    Sun,
    /// Small, cool and orange-red.
    RedDwarf,
    /// Hot, blue and dazzling.
    BlueGiant,
}

impl StarKind {
    /// Every kind, in menu order.
    pub const ALL: [StarKind; 3] = [StarKind::Sun, StarKind::RedDwarf, StarKind::BlueGiant];

    /// Stable lowercase id (i18n keys).
    pub fn id(self) -> &'static str {
        match self {
            Self::Sun => "sun",
            Self::RedDwarf => "red-dwarf",
            Self::BlueGiant => "blue-giant",
        }
    }
}

/// Everything that defines a star and its lens flare. Plain data: the editor changes it through
/// an undo-able command and the renderer turns it into shaders. The radius is the node's scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StarParams {
    /// Seed of the surface granulation and of the flare layout.
    pub seed: u64,
    /// Surface temperature in kelvins, `1500..=40000`: sets the colour of the light.
    pub temperature: f32,
    /// Brightness of the star, `0.2..=8`.
    pub intensity: f32,
    /// Contrast of the boiling surface (granules and cool spots), `0..=1`.
    pub granulation: f32,
    /// Size and strength of the glow around the star, `0..=1`.
    pub corona: f32,
    /// Overall strength of the lens flare, `0..=1` (0 = none: no flare is drawn at all).
    pub flare: f32,
    /// Number of ghosts, `0..=8`.
    pub ghosts: u32,
    /// Number of diffraction spike lines, `0..=4` (2 = a cross).
    pub streaks: u32,
    /// Length of the spikes, `0..=1`.
    pub streak_length: f32,
    /// Strength of the ring around the star, `0..=1`.
    pub halo: f32,
    /// Colour fringes on the ring and the ghosts, `0..=1`.
    pub dispersion: f32,
}

impl StarParams {
    /// A star of `kind` with its usual look, laid out by `seed`.
    pub fn new(kind: StarKind, seed: u64) -> Self {
        let base = Self {
            seed,
            temperature: 5800.0,
            intensity: 2.0,
            granulation: 0.5,
            corona: 0.5,
            flare: 0.6,
            ghosts: 5,
            streaks: 2,
            streak_length: 0.5,
            halo: 0.4,
            dispersion: 0.4,
        };
        match kind {
            StarKind::Sun => base,
            StarKind::RedDwarf => Self {
                temperature: 3200.0,
                intensity: 1.2,
                corona: 0.3,
                flare: 0.4,
                ghosts: 3,
                streaks: 1,
                streak_length: 0.35,
                ..base
            },
            StarKind::BlueGiant => Self {
                temperature: 18000.0,
                intensity: 4.0,
                granulation: 0.3,
                corona: 0.8,
                flare: 0.8,
                ghosts: 6,
                streaks: 3,
                streak_length: 0.7,
                halo: 0.55,
                ..base
            },
        }
    }

    /// Checks every number: finite and inside its documented range.
    pub fn validate(&self) -> Result<(), StarError> {
        let in_range = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
        let unit_range = |v: f32| in_range(v, 0.0, 1.0);
        let checks = [
            (
                "temperature",
                in_range(self.temperature, TEMPERATURE_RANGE.0, TEMPERATURE_RANGE.1),
            ),
            ("intensity", in_range(self.intensity, 0.2, 8.0)),
            ("granulation", unit_range(self.granulation)),
            ("corona", unit_range(self.corona)),
            ("flare", unit_range(self.flare)),
            ("ghosts", self.ghosts <= MAX_GHOSTS),
            ("streaks", self.streaks <= MAX_STREAKS),
            ("streak_length", unit_range(self.streak_length)),
            ("halo", unit_range(self.halo)),
            ("dispersion", unit_range(self.dispersion)),
        ];
        match checks.iter().find(|(_, ok)| !ok) {
            Some((name, _)) => Err(StarError::OutOfRange(name)),
            None => Ok(()),
        }
    }

    /// The same star with the next seed (other granules, other ghost layout).
    pub fn reroll(&self) -> Self {
        let mut state = self.seed ^ 0x57A2_F1A2_E000_0001;
        Self {
            seed: crate::world::splitmix(&mut state),
            ..*self
        }
    }

    /// Offset added to the direction before the surface noise, from the seed. Each part is in
    /// `[0, 64)`, small enough for `f32` to keep the noise detail.
    pub fn seed_offset(&self) -> [f32; 3] {
        let mut state = self.seed;
        [0; 3].map(|_| 64.0 * unit(&mut state))
    }

    /// Fraction in `[0, 1)` that lays out the flare (ghost places, spike turn); passed to the
    /// shader as is.
    pub fn flare_phase(&self) -> f32 {
        let mut state = self.seed ^ 0xF1A2_E5ED_0000_0007;
        unit(&mut state).min(0.999_999)
    }

    /// Linear RGB colour of the star's light, from its temperature (see [`star_color`]).
    pub fn color(&self) -> [f32; 3] {
        star_color(self.temperature)
    }
}

/// Key points of the colour of a hot body: `(temperature, linear rgb)`, the brightest channel at 1.
const COLOR_TABLE: [(f32, [f32; 3]); 9] = [
    (1500.0, [1.0, 0.22, 0.02]),
    (2500.0, [1.0, 0.40, 0.09]),
    (3500.0, [1.0, 0.57, 0.26]),
    (4500.0, [1.0, 0.72, 0.45]),
    (5800.0, [1.0, 0.88, 0.70]),
    (7500.0, [0.95, 0.93, 0.95]),
    (10000.0, [0.76, 0.84, 1.0]),
    (20000.0, [0.56, 0.69, 1.0]),
    (40000.0, [0.45, 0.58, 1.0]),
];

/// Linear RGB colour (brightest channel 1) of light from a surface at `kelvin`: red-orange when
/// cool, white near 6000 K, blue when hot. The temperature is clamped to the supported range.
pub fn star_color(kelvin: f32) -> [f32; 3] {
    let t = kelvin.clamp(TEMPERATURE_RANGE.0, TEMPERATURE_RANGE.1);
    let upper = COLOR_TABLE
        .iter()
        .position(|&(k, _)| k >= t)
        .unwrap_or(COLOR_TABLE.len() - 1)
        .max(1);
    let (k0, c0) = COLOR_TABLE[upper - 1];
    let (k1, c1) = COLOR_TABLE[upper];
    let f = ((t.log2() - k0.log2()) / (k1.log2() - k0.log2())).clamp(0.0, 1.0);
    [0, 1, 2].map(|i| c0[i] + (c1[i] - c0[i]) * f)
}

/// One ghost of the lens flare.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ghost {
    /// Place along the line from the middle of the screen through the star: 0 = the middle,
    /// 1 = the star, negative = on the other side of the middle.
    pub scale: f32,
    /// Half-size, in half-heights of the screen.
    pub size: f32,
    /// Position in the rainbow, `0..1`, that tints it.
    pub hue: f32,
}

/// The ghosts of `star`, in drawing order. A pure function of the seed and the ghost count
/// (`shaders/star.wgsl` has the same formulas).
pub fn flare_ghosts(star: &StarParams) -> Vec<Ghost> {
    let phase = star.flare_phase();
    (0..star.ghosts)
        .map(|i| {
            let k = (i + 1) as f32;
            let a = (0.618_034 * k + phase).fract();
            let b = (0.381_966 * k + 7.0 * phase).fract();
            let scale = if i % 2 == 0 {
                -(0.2 + 1.3 * a)
            } else {
                0.15 + 0.7 * a
            };
            Ghost {
                scale,
                size: 0.03 + 0.12 * b * b,
                hue: (a + b).fract(),
            }
        })
        .collect()
}
