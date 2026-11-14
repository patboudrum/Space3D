//! Storage of the post-processing (format version 19).

use serde::{Deserialize, Serialize};
use space3d_spacekit::PostParams;

use super::ProjectError;

/// The post-processing as written in the file; every field has a default, so a file written
/// before a setting existed still loads.
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct PostDoc {
    bloom: bool,
    bloom_threshold: f32,
    bloom_intensity: f32,
    bloom_radius: f32,
    taa: bool,
    taa_feedback: f32,
}

impl Default for PostDoc {
    fn default() -> Self {
        Self::from_post(&PostParams::default())
    }
}

impl PostDoc {
    pub(super) fn from_post(p: &PostParams) -> Self {
        Self {
            bloom: p.bloom,
            bloom_threshold: p.bloom_threshold,
            bloom_intensity: p.bloom_intensity,
            bloom_radius: p.bloom_radius,
            taa: p.taa,
            taa_feedback: p.taa_feedback,
        }
    }

    /// The parameters, refused if a value is out of range (a hand-edited file).
    pub(super) fn to_post(&self) -> Result<PostParams, ProjectError> {
        let post = PostParams {
            bloom: self.bloom,
            bloom_threshold: self.bloom_threshold,
            bloom_intensity: self.bloom_intensity,
            bloom_radius: self.bloom_radius,
            taa: self.taa,
            taa_feedback: self.taa_feedback,
        };
        post.validate()
            .map_err(|e| ProjectError::Invalid(e.to_string()))?;
        Ok(post)
    }
}
