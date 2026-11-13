//! Storage of a star node (format version 11).

use serde::{Deserialize, Serialize};
use space3d_spacekit::{StarKind, StarParams};

use super::ProjectError;

/// A star as written in the file. Every field but the seed has a default (those of the sun), so
/// a file written before a setting existed still loads.
#[derive(Serialize, Deserialize)]
pub(super) struct StarDoc {
    #[serde(default)]
    seed: u64,
    #[serde(default)]
    temperature: Option<f32>,
    #[serde(default)]
    intensity: Option<f32>,
    #[serde(default)]
    granulation: Option<f32>,
    #[serde(default)]
    corona: Option<f32>,
    #[serde(default)]
    flare: Option<f32>,
    #[serde(default)]
    ghosts: Option<u32>,
    #[serde(default)]
    streaks: Option<u32>,
    #[serde(default)]
    streak_length: Option<f32>,
    #[serde(default)]
    halo: Option<f32>,
    #[serde(default)]
    dispersion: Option<f32>,
}

impl StarDoc {
    pub(super) fn from_star(s: &StarParams) -> Self {
        Self {
            seed: s.seed,
            temperature: Some(s.temperature),
            intensity: Some(s.intensity),
            granulation: Some(s.granulation),
            corona: Some(s.corona),
            flare: Some(s.flare),
            ghosts: Some(s.ghosts),
            streaks: Some(s.streaks),
            streak_length: Some(s.streak_length),
            halo: Some(s.halo),
            dispersion: Some(s.dispersion),
        }
    }

    /// The parameters, refused if a value is out of range.
    pub(super) fn to_star(&self, node: u64) -> Result<StarParams, ProjectError> {
        let base = StarParams::new(StarKind::Sun, self.seed);
        let star = StarParams {
            temperature: self.temperature.unwrap_or(base.temperature),
            intensity: self.intensity.unwrap_or(base.intensity),
            granulation: self.granulation.unwrap_or(base.granulation),
            corona: self.corona.unwrap_or(base.corona),
            flare: self.flare.unwrap_or(base.flare),
            ghosts: self.ghosts.unwrap_or(base.ghosts),
            streaks: self.streaks.unwrap_or(base.streaks),
            streak_length: self.streak_length.unwrap_or(base.streak_length),
            halo: self.halo.unwrap_or(base.halo),
            dispersion: self.dispersion.unwrap_or(base.dispersion),
            ..base
        };
        star.validate()
            .map_err(|e| ProjectError::Invalid(format!("node {node}: {e}")))?;
        Ok(star)
    }
}
