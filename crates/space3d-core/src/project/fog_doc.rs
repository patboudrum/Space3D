//! Storage of the fog (format version 16; `rays` and `noise` came later and default to "none", so
//! no version bump).

use serde::{Deserialize, Serialize};
use space3d_spacekit::{FogNoise, FogParams};

use super::ProjectError;

/// The density noise as written (all fields default to the pattern of [`FogNoise::default`]).
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct NoiseDoc {
    amount: f32,
    scale: f32,
    octaves: u32,
    seed: u32,
}

impl Default for NoiseDoc {
    fn default() -> Self {
        Self::from_noise(&FogNoise::default())
    }
}

impl NoiseDoc {
    pub(super) fn from_noise(n: &FogNoise) -> Self {
        Self {
            amount: n.amount,
            scale: n.scale,
            octaves: n.octaves,
            seed: n.seed,
        }
    }

    pub(super) fn to_noise(&self) -> FogNoise {
        FogNoise {
            amount: self.amount,
            scale: self.scale,
            octaves: self.octaves,
            seed: self.seed,
        }
    }
}

/// The fog as written in the file; every field has a default, so a file written before a setting
/// existed still loads.
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct FogDoc {
    enabled: bool,
    color: [f32; 3],
    visibility: f32,
    height: f32,
    base: f32,
    glow: f32,
    sky: f32,
    rays: f32,
    noise: NoiseDoc,
}

impl Default for FogDoc {
    fn default() -> Self {
        Self::from_fog(&FogParams::default())
    }
}

impl FogDoc {
    pub(super) fn from_fog(f: &FogParams) -> Self {
        Self {
            enabled: f.enabled,
            color: f.color,
            visibility: f.visibility,
            height: f.height,
            base: f.base,
            glow: f.glow,
            sky: f.sky,
            rays: f.rays,
            noise: NoiseDoc::from_noise(&f.noise),
        }
    }

    /// The parameters, refused if a value is out of range (a hand-edited file).
    pub(super) fn to_fog(&self) -> Result<FogParams, ProjectError> {
        let fog = FogParams {
            enabled: self.enabled,
            color: self.color,
            visibility: self.visibility,
            height: self.height,
            base: self.base,
            glow: self.glow,
            sky: self.sky,
            rays: self.rays,
            noise: self.noise.to_noise(),
        };
        fog.validate()
            .map_err(|e| ProjectError::Invalid(e.to_string()))?;
        Ok(fog)
    }
}
