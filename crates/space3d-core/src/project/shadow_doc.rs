//! Storage of the shadows (format version 17).

use serde::{Deserialize, Serialize};
use space3d_spacekit::ShadowParams;

use super::ProjectError;

/// The shadows as written in the file; every field has a default, so a file written before a
/// setting existed still loads.
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct ShadowDoc {
    enabled: bool,
    resolution: u32,
    cascades: u32,
    distance: f32,
    strength: f32,
    softness: f32,
    bias: f32,
}

impl Default for ShadowDoc {
    fn default() -> Self {
        Self::from_shadows(&ShadowParams::default())
    }
}

impl ShadowDoc {
    pub(super) fn from_shadows(s: &ShadowParams) -> Self {
        Self {
            enabled: s.enabled,
            resolution: s.resolution,
            cascades: s.cascades,
            distance: s.distance,
            strength: s.strength,
            softness: s.softness,
            bias: s.bias,
        }
    }

    /// The parameters, refused if a value is out of range (a hand-edited file).
    pub(super) fn to_shadows(&self) -> Result<ShadowParams, ProjectError> {
        let shadows = ShadowParams {
            enabled: self.enabled,
            resolution: self.resolution,
            cascades: self.cascades,
            distance: self.distance,
            strength: self.strength,
            softness: self.softness,
            bias: self.bias,
        };
        shadows
            .validate()
            .map_err(|e| ProjectError::Invalid(e.to_string()))?;
        Ok(shadows)
    }
}
