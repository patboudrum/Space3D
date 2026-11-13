//! Storage of the ambient occlusion (format version 18).

use serde::{Deserialize, Serialize};
use space3d_spacekit::AoParams;

use super::ProjectError;

/// The occlusion as written in the file; every field has a default, so a file written before a
/// setting existed still loads.
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct AoDoc {
    enabled: bool,
    radius: f32,
    intensity: f32,
    quality: u32,
}

impl Default for AoDoc {
    fn default() -> Self {
        Self::from_ao(&AoParams::default())
    }
}

impl AoDoc {
    pub(super) fn from_ao(a: &AoParams) -> Self {
        Self {
            enabled: a.enabled,
            radius: a.radius,
            intensity: a.intensity,
            quality: a.quality,
        }
    }

    /// The parameters, refused if a value is out of range (a hand-edited file).
    pub(super) fn to_ao(&self) -> Result<AoParams, ProjectError> {
        let ao = AoParams {
            enabled: self.enabled,
            radius: self.radius,
            intensity: self.intensity,
            quality: self.quality,
        };
        ao.validate()
            .map_err(|e| ProjectError::Invalid(e.to_string()))?;
        Ok(ao)
    }
}
