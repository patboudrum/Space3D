//! Procedural planets: their parameters and the CPU reference of the surface the shader draws.
//!
//! A planet is a sphere whose look is a pure function of the direction from its centre
//! ([`planet_surface`]); `shaders/mesh_lit.wgsl` mirrors it, so the CPU can describe a planet
//! (tests, and later the path tracer) with the very surface the viewport shows.

use thiserror::Error;

use crate::sky::{fbm, mix, smoothstep, value_noise};
use crate::world::{splitmix, unit};

/// Why a [`PlanetParams`] was refused.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PlanetError {
    /// A number is NaN, infinite or outside its range (the field name is given).
    #[error("planet parameter `{0}` is out of range")]
    OutOfRange(&'static str),
}

/// The family of a planet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PlanetKind {
    /// Oceans, continents, mountains and polar caps.
    Terrestrial,
    /// Banded clouds and storms, no solid surface.
    Gas,
    /// Frozen crust with cracks.
    Ice,
    /// Airless and cratered.
    Moon,
}

impl PlanetKind {
    /// Every kind, in menu order.
    pub const ALL: [PlanetKind; 4] = [
        PlanetKind::Terrestrial,
        PlanetKind::Gas,
        PlanetKind::Ice,
        PlanetKind::Moon,
    ];

    /// Stable lowercase id (project files, i18n keys).
    pub fn id(self) -> &'static str {
        match self {
            Self::Terrestrial => "terrestrial",
            Self::Gas => "gas",
            Self::Ice => "ice",
            Self::Moon => "moon",
        }
    }

    /// Reverse of [`PlanetKind::id`].
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }

    /// Number sent to the shader (0 is "not a planet").
    pub fn shader_code(self) -> u32 {
        match self {
            Self::Terrestrial => 1,
            Self::Gas => 2,
            Self::Ice => 3,
            Self::Moon => 4,
        }
    }

    /// Whether the kind has a solid surface (under any clouds and city lights).
    pub fn has_ground(self) -> bool {
        !matches!(self, Self::Gas)
    }

    /// Whether the kind can have clouds: not a gas giant (its bands are its clouds) and not an
    /// airless moon.
    pub fn has_clouds(self) -> bool {
        matches!(self, Self::Terrestrial | Self::Ice)
    }

    /// Usual `(atmosphere, atmosphere colour, clouds)` of a new planet of this kind.
    fn base_atmosphere(self) -> (f32, [f32; 3], f32) {
        match self {
            Self::Terrestrial => (0.5, [0.25, 0.50, 1.0], 0.5),
            Self::Gas => (0.4, [0.95, 0.72, 0.45], 0.0),
            Self::Ice => (0.3, [0.55, 0.78, 1.0], 0.2),
            Self::Moon => (0.0, [0.6, 0.6, 0.6], 0.0),
        }
    }

    /// Colours a new planet of this kind starts with (see [`PlanetParams::palette`]).
    fn base_palette(self) -> [[f32; 3]; 3] {
        match self {
            Self::Terrestrial => [[0.02, 0.10, 0.38], [0.10, 0.26, 0.06], [0.38, 0.31, 0.22]],
            Self::Gas => [[0.76, 0.56, 0.34], [0.50, 0.26, 0.15], [0.88, 0.82, 0.70]],
            Self::Ice => [[0.58, 0.74, 0.90], [0.08, 0.28, 0.55], [0.93, 0.97, 1.0]],
            Self::Moon => [[0.52, 0.50, 0.47], [0.20, 0.20, 0.22], [0.78, 0.76, 0.72]],
        }
    }
}

/// Everything that defines the look of a planet. Plain data: the editor changes it through an
/// undo-able command and the renderer turns it into a shader. The radius is the node's scale.
///
/// The three colours mean, by kind: terrestrial = ocean, lowland, highland; gas = light band,
/// dark band, storm; ice = ice, crack, frost; moon = highland, plain, crater rim.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanetParams {
    /// Family of the planet.
    pub kind: PlanetKind,
    /// Seed of the surface layout.
    pub seed: u64,
    /// Size of the features (continents, bands, plates; higher = smaller), `0.5..=6`.
    pub scale: f32,
    /// Terrestrial / ice: height of the relief; gas: strength of the turbulence, `0..=1`.
    pub relief: f32,
    /// Terrestrial: share of oceans; gas: storms; ice: cracks, `0..=1`.
    pub coverage: f32,
    /// Terrestrial: size of the polar ice caps, `0..=1` (ignored by the other kinds).
    pub caps: f32,
    /// Three linear RGB colours (each `0..=1`).
    pub palette: [[f32; 3]; 3],
    /// Thickness and density of the atmosphere halo, `0..=1` (0 = none).
    pub atmosphere: f32,
    /// Linear RGB colour of the atmosphere (each `0..=1`).
    pub atmosphere_color: [f32; 3],
    /// Terrestrial / ice: share of the sky covered by clouds, `0..=1` (ignored by gas giants).
    pub clouds: f32,
    /// Terrestrial: brightness of the city lights on the night side, `0..=1`.
    pub city_lights: f32,
    /// Opacity of the ring system, `0..=1` (0 = no ring). The ring lies in the planet's equatorial
    /// plane (tilt the node to tilt the ring).
    pub ring: f32,
    /// Inner edge of the ring, in planet radii, `1.1..=3.0`.
    pub ring_inner: f32,
    /// Outer edge of the ring, in planet radii, `1.2..=5.0` and at least 0.1 past the inner edge.
    pub ring_outer: f32,
    /// Linear RGB colour of the ring (each `0..=1`).
    pub ring_color: [f32; 3],
}

impl PlanetParams {
    /// A planet of `kind` with its usual look, laid out by `seed`.
    pub fn new(kind: PlanetKind, seed: u64) -> Self {
        let (scale, coverage) = match kind {
            PlanetKind::Terrestrial => (2.0, 0.5),
            PlanetKind::Gas => (2.0, 0.3),
            PlanetKind::Ice => (2.0, 0.5),
            PlanetKind::Moon => (2.0, 0.4),
        };
        Self {
            kind,
            seed,
            scale,
            relief: 0.5,
            coverage,
            caps: 0.5,
            palette: kind.base_palette(),
            atmosphere: kind.base_atmosphere().0,
            atmosphere_color: kind.base_atmosphere().1,
            clouds: kind.base_atmosphere().2,
            city_lights: if kind == PlanetKind::Terrestrial {
                0.5
            } else {
                0.0
            },
            ring: 0.0,
            ring_inner: 1.5,
            ring_outer: 2.5,
            ring_color: [0.78, 0.70, 0.58],
        }
    }

    /// Checks every number: finite and inside its documented range.
    pub fn validate(&self) -> Result<(), PlanetError> {
        let in_range = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
        let checks = [
            ("scale", in_range(self.scale, 0.5, 6.0)),
            ("relief", in_range(self.relief, 0.0, 1.0)),
            ("coverage", in_range(self.coverage, 0.0, 1.0)),
            ("caps", in_range(self.caps, 0.0, 1.0)),
            ("atmosphere", in_range(self.atmosphere, 0.0, 1.0)),
            ("clouds", in_range(self.clouds, 0.0, 1.0)),
            ("city_lights", in_range(self.city_lights, 0.0, 1.0)),
            ("ring", in_range(self.ring, 0.0, 1.0)),
            ("ring_inner", in_range(self.ring_inner, 1.1, 3.0)),
            ("ring_outer", in_range(self.ring_outer, 1.2, 5.0)),
            (
                "ring_outer",
                self.ring_outer >= self.ring_inner + 0.1 - 1e-4,
            ),
            (
                "ring_color",
                self.ring_color.iter().all(|&c| in_range(c, 0.0, 1.0)),
            ),
            (
                "atmosphere_color",
                self.atmosphere_color.iter().all(|&c| in_range(c, 0.0, 1.0)),
            ),
            (
                "palette",
                self.palette
                    .iter()
                    .flatten()
                    .all(|&c| in_range(c, 0.0, 1.0)),
            ),
        ];
        match checks.iter().find(|(_, ok)| !ok) {
            Some((name, _)) => Err(PlanetError::OutOfRange(name)),
            None => Ok(()),
        }
    }

    /// Another planet of the same kind and settings: next seed, and the usual colours of the kind
    /// turned around the grey axis by a random angle (an alien ocean, a green gas giant...).
    /// Deterministic in `self.seed`.
    pub fn reroll(&self) -> Self {
        let mut state = self.seed ^ 0x9E7A_5EED_B10C_0001;
        let seed = splitmix(&mut state);
        let angle = (unit(&mut state) - 0.5) * 2.0 * 1.2;
        let (sin, cos) = angle.sin_cos();
        // Rodrigues rotation about (1, 1, 1) / sqrt(3).
        let k = 1.0 / 3.0;
        let turn = |c: [f32; 3]| {
            let row = |i: usize| {
                let (a, b) = ((i + 1) % 3, (i + 2) % 3);
                c[i] * (cos + (1.0 - cos) * k)
                    + c[a] * ((1.0 - cos) * k - sin * 0.577_350_3)
                    + c[b] * ((1.0 - cos) * k + sin * 0.577_350_3)
            };
            [row(0), row(1), row(2)].map(|v| v.clamp(0.0, 1.0))
        };
        Self {
            seed,
            palette: self.kind.base_palette().map(turn),
            ..*self
        }
    }

    /// Offset added to the direction before the noise, derived from the seed. Each part is in
    /// `[0, 64)`, small enough for `f32` to keep the noise detail.
    pub fn seed_offset(&self) -> [f32; 3] {
        let mut state = self.seed;
        [0; 3].map(|_| 64.0 * unit(&mut state))
    }
}

/// The surface of a planet at one point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanetSurface {
    /// Linear base colour.
    pub albedo: [f32; 3],
    /// 0 = mirror-like (oceans, ice), 1 = rough.
    pub roughness: f32,
    /// Relief in `0..=1` (0 on the sea, on gas): the shader bends the normal along its slope.
    pub height: f32,
    /// Density of the settlements in `0..=1` (already scaled by `city_lights`; 0 off the land
    /// and on the other kinds): they glow on the night side.
    pub city: f32,
}

const SNOW: [f32; 3] = [0.88, 0.91, 0.95];

pub(crate) fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| mix(a[i], b[i], t))
}

pub(crate) fn shifted(p: [f32; 3], offset: [f32; 3], k: f32, salt: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| p[i] * k + offset[i] + salt)
}

/// The look of the planet along the unit vector `dir` (from its centre, in its own space).
pub fn planet_surface(planet: &PlanetParams, dir: [f32; 3]) -> PlanetSurface {
    let offset = planet.seed_offset();
    let q = shifted(dir, offset, planet.scale, 0.0);
    let [c0, c1, c2] = planet.palette;
    match planet.kind {
        PlanetKind::Terrestrial => {
            let h = fbm(q);
            let detail = fbm(shifted(q, [0.0; 3], 4.0, 17.0));
            let level = 0.34 + 0.32 * planet.coverage;
            let elev = ((h - level) / (0.72 - level)).clamp(0.0, 1.0);
            let sea_depth = smoothstep(0.0, 0.25, level - h);
            let ocean = mix3(mix3(c0, c1, 0.3), c0.map(|c| c * 0.5), sea_depth);
            let tone = 0.85 + 0.3 * detail;
            let land = mix3(c1, c2, smoothstep(0.2, 0.8, elev + (detail - 0.5) * 0.6))
                .map(|c| (c * tone).min(1.0));
            let is_land = smoothstep(level - 0.012, level + 0.012, h);
            let ground = mix3(ocean, land, is_land);
            let edge = 1.0 - 0.45 * planet.caps;
            let polar = if planet.caps > 0.0 {
                smoothstep(
                    edge - 0.05,
                    edge + 0.05,
                    dir[1].abs() + (detail - 0.5) * 0.2,
                )
            } else {
                0.0
            };
            // Settlements: patches on low land away from the ice, with fine grain inside.
            let patch = smoothstep(0.55, 0.7, fbm(shifted(q, [0.0; 3], 1.5, 41.0)));
            let grain = 0.35 + 0.65 * smoothstep(0.45, 0.65, fbm(shifted(q, [0.0; 3], 14.0, 53.0)));
            let lowland = 1.0 - smoothstep(0.3, 0.8, elev);
            let city = (is_land * (1.0 - polar) * lowland * patch * grain * planet.city_lights)
                .clamp(0.0, 1.0);
            PlanetSurface {
                albedo: mix3(ground, SNOW, polar),
                roughness: mix(mix(0.15, 0.85, is_land), 0.55, polar),
                height: (h - level).max(0.0) / (1.0 - level) * (1.0 - polar * 0.7),
                city,
            }
        }
        PlanetKind::Gas => {
            let warp = (fbm(shifted(q, [0.0; 3], 0.6, 5.0)) - 0.5) * planet.relief * 2.0;
            let band_pos = dir[1] * planet.scale * 2.5 + warp * 1.5;
            let band = 0.65 * value_noise([band_pos, offset[0], offset[2]])
                + 0.35 * value_noise([band_pos * 2.3, offset[0] + 5.0, offset[2] + 9.0]);
            let stripe = smoothstep(0.25, 0.75, band);
            let tone = 0.9 + 0.2 * fbm(shifted(q, [0.0; 3], 3.0, 11.0));
            let body = mix3(c0, c1, stripe).map(|c| (c * tone).min(1.0));
            let stretched = [
                dir[0] * planet.scale * 1.6 + offset[0] + 20.0,
                dir[1] * planet.scale * 4.0 + offset[1] + 20.0,
                dir[2] * planet.scale * 1.6 + offset[2] + 20.0,
            ];
            let thr = 0.78 - 0.18 * planet.coverage;
            let spot = smoothstep(thr, thr + 0.05, fbm(stretched));
            PlanetSurface {
                albedo: mix3(body, c2, spot * 0.85),
                roughness: 0.75,
                height: 0.0,
                city: 0.0,
            }
        }
        PlanetKind::Moon => crate::moon::moon_surface(planet, dir),
        PlanetKind::Ice => {
            let h = fbm(q);
            let base = mix3(c0, c2, smoothstep(0.35, 0.65, h));
            let ridge = 1.0 - (2.0 * fbm(shifted(q, [0.0; 3], 1.5, 7.0)) - 1.0).abs();
            let thr = 0.975 - 0.05 * planet.coverage;
            let crack = smoothstep(thr, thr + 0.015, ridge) * (planet.coverage * 4.0).min(1.0);
            let frost = 0.92 + 0.16 * fbm(shifted(q, [0.0; 3], 8.0, 3.0));
            PlanetSurface {
                albedo: mix3(base.map(|c| (c * frost).min(1.0)), c1, crack * 0.9),
                roughness: mix(0.2, 0.5, crack),
                height: (h * 0.6 - crack * 0.5 + 0.4).clamp(0.0, 1.0),
                city: 0.0,
            }
        }
    }
}
