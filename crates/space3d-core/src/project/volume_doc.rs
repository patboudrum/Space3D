//! Storage of a volume node (format version 20; the soft edge and the noise were added to it without a new version).

use serde::{Deserialize, Serialize};
use space3d_spacekit::{VolumeParams, VolumeShape};

use super::ProjectError;
use super::fog_doc::NoiseDoc;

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
    #[serde(default)]
    edge: Option<f32>,
    #[serde(default)]
    noise: Option<NoiseDoc>,
}

impl VolumeDoc {
    pub(super) fn from_volume(v: &VolumeParams) -> Self {
        Self {
            shape: v.shape.id().to_owned(),
            density: Some(v.density),
            color: Some(v.color),
            glow: Some(v.glow),
            edge: Some(v.edge),
            noise: Some(NoiseDoc::from_noise(&v.noise)),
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
            edge: self.edge.unwrap_or(base.edge),
            noise: self.noise.as_ref().map_or(base.noise, NoiseDoc::to_noise),
        };
        volume
            .validate()
            .map_err(|e| ProjectError::Invalid(format!("node {node}: {e}")))?;
        Ok(volume)
    }
}
