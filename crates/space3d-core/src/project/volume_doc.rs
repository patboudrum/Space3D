//! Storage of a volume node (format version 20).

use serde::{Deserialize, Serialize};
use space3d_spacekit::{VolumeParams, VolumeShape};

use super::ProjectError;

/// A volume as written in the file. Every field but the shape has a default, so a file written
/// before a setting existed still loads.
#[derive(Serialize, Deserialize)]
pub(super) struct VolumeDoc {
    shape: String,
    #[serde(default)]
    density: Option<f32>,
    #[serde(default)]
    color: Option<[f32; 3]>,
    #[serde(default)]
    glow: Option<f32>,
}

impl VolumeDoc {
    pub(super) fn from_volume(v: &VolumeParams) -> Self {
        Self {
            shape: v.shape.id().to_owned(),
            density: Some(v.density),
            color: Some(v.color),
            glow: Some(v.glow),
        }
    }

    /// The parameters, refused if the shape is unknown or a value is out of range.
    pub(super) fn to_volume(&self, node: u64) -> Result<VolumeParams, ProjectError> {
        let shape = VolumeShape::from_id(&self.shape).ok_or_else(|| {
            ProjectError::Invalid(format!(
                "node {node} has unknown volume shape `{}`",
                self.shape
            ))
        })?;
        let base = VolumeParams::default();
        let volume = VolumeParams {
            shape,
            density: self.density.unwrap_or(base.density),
            color: self.color.unwrap_or(base.color),
            glow: self.glow.unwrap_or(base.glow),
        };
        volume
            .validate()
            .map_err(|e| ProjectError::Invalid(format!("node {node}: {e}")))?;
        Ok(volume)
    }
}
