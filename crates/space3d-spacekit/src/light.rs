//! Scene lights: sun (directional), point and rectangular area lights.
//!
//! A light is plain data attached to a node: its position and aim come from the node's transform
//! (a light shines along its local `-Z` axis). Units: a sun's `intensity` is the strength of the
//! light it sends (the sky's key light is about 1); a point or area light's `intensity` is the
//! strength one unit of distance away, falling off with the square of the distance.

use thiserror::Error;

/// Most lights the real-time renderer shades with at once (the first ones of the scene).
pub const MAX_LIGHTS: usize = 8;
/// Largest sun intensity.
pub const MAX_SUN_INTENSITY: f32 = 30.0;
/// Largest point / area intensity.
pub const MAX_LOCAL_INTENSITY: f32 = 5000.0;
/// Largest apparent diameter of a sun, in degrees.
pub const MAX_SUN_DIAMETER: f32 = 20.0;
/// Largest radius of a point light and side of an area light, in scene units.
pub const MAX_LIGHT_SIZE: f32 = 500.0;
/// Smallest side of an area light, in scene units.
pub const MIN_AREA_SIDE: f32 = 0.01;

/// Why a [`LightParams`] was refused.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LightError {
    /// A number is NaN, infinite or outside its range (the field name is given).
    #[error("light parameter `{0}` is out of range")]
    OutOfRange(&'static str),
}

/// The three kinds of light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LightKind {
    /// Parallel rays from far away, with a small apparent size (softens the highlight).
    Sun,
    /// A glowing ball: light in every direction, falling off with distance.
    Point,
    /// A glowing rectangle that shines on one side (along the node's `-Z`).
    Area,
}

impl LightKind {
    /// Every kind, in menu order.
    pub const ALL: [LightKind; 3] = [LightKind::Sun, LightKind::Point, LightKind::Area];

    /// Stable lowercase id (file format, i18n keys).
    pub fn id(self) -> &'static str {
        match self {
            Self::Sun => "sun",
            Self::Point => "point",
            Self::Area => "area",
        }
    }

    /// The kind with this [`Self::id`].
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }

    /// Largest intensity for this kind.
    pub fn max_intensity(self) -> f32 {
        match self {
            Self::Sun => MAX_SUN_INTENSITY,
            Self::Point | Self::Area => MAX_LOCAL_INTENSITY,
        }
    }
}

/// Everything that defines a light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightParams {
    /// Which kind of light.
    pub kind: LightKind,
    /// Linear colour, each channel `0..=1`.
    pub color: [f32; 3],
    /// Strength (see the module docs), `0..=` [`LightKind::max_intensity`].
    pub intensity: f32,
    /// Sun: apparent diameter in degrees. Point: radius. Area: width. Scene units otherwise.
    pub size: f32,
    /// Area: height. Unused by the other kinds.
    pub height: f32,
}

impl LightParams {
    /// A light of `kind` with its usual look.
    pub fn new(kind: LightKind) -> Self {
        match kind {
            LightKind::Sun => Self {
                kind,
                color: [1.0, 0.96, 0.90],
                intensity: 3.0,
                size: 1.0,
                height: 1.0,
            },
            LightKind::Point => Self {
                kind,
                color: [1.0, 0.92, 0.80],
                intensity: 40.0,
                size: 0.2,
                height: 1.0,
            },
            LightKind::Area => Self {
                kind,
                color: [0.90, 0.95, 1.0],
                intensity: 60.0,
                size: 3.0,
                height: 2.0,
            },
        }
    }

    /// Checks every number: finite and inside its range.
    pub fn validate(&self) -> Result<(), LightError> {
        let in_range = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
        let (size_lo, size_hi) = match self.kind {
            LightKind::Sun => (0.0, MAX_SUN_DIAMETER),
            LightKind::Point => (0.0, MAX_LIGHT_SIZE),
            LightKind::Area => (MIN_AREA_SIDE, MAX_LIGHT_SIZE),
        };
        let height_lo = if self.kind == LightKind::Area {
            MIN_AREA_SIDE
        } else {
            0.0
        };
        let checks = [
            ("color", self.color.iter().all(|&c| in_range(c, 0.0, 1.0))),
            (
                "intensity",
                in_range(self.intensity, 0.0, self.kind.max_intensity()),
            ),
            ("size", in_range(self.size, size_lo, size_hi)),
            ("height", in_range(self.height, height_lo, MAX_LIGHT_SIZE)),
        ];
        match checks.into_iter().find(|(_, ok)| !ok) {
            Some((name, _)) => Err(LightError::OutOfRange(name)),
            None => Ok(()),
        }
    }

    /// The colour times the intensity: what the shader multiplies by.
    pub fn radiance(&self) -> [f32; 3] {
        self.color.map(|c| c * self.intensity)
    }
}
