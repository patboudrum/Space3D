//! Storage of a planet node (format version 8).

use serde::{Deserialize, Serialize};
use space3d_spacekit::{PlanetKind, PlanetParams};

use super::ProjectError;

/// A planet as written in the file. Every field but the kind has a default, so a file written
/// before a setting existed still loads.
#[derive(Serialize, Deserialize)]
pub(super) struct PlanetDoc {
    kind: String,
    #[serde(default)]
    seed: u64,
    #[serde(default)]
    scale: Option<f32>,
    #[serde(default)]
    relief: Option<f32>,
    #[serde(default)]
    coverage: Option<f32>,
    #[serde(default)]
    caps: Option<f32>,
    #[serde(default)]
    palette: Option<[[f32; 3]; 3]>,
}

impl PlanetDoc {
    pub(super) fn from_planet(p: &PlanetParams) -> Self {
        Self {
            kind: p.kind.id().to_owned(),
            seed: p.seed,
            scale: Some(p.scale),
            relief: Some(p.relief),
            coverage: Some(p.coverage),
            caps: Some(p.caps),
            palette: Some(p.palette),
        }
    }

    /// The parameters, refused if the kind is unknown or a value is out of range.
    pub(super) fn to_planet(&self, node: u64) -> Result<PlanetParams, ProjectError> {
        let invalid = |what: String| ProjectError::Invalid(format!("node {node}: {what}"));
        let kind = PlanetKind::from_id(&self.kind)
            .ok_or_else(|| invalid(format!("unknown planet kind `{}`", self.kind)))?;
        let base = PlanetParams::new(kind, self.seed);
        let planet = PlanetParams {
            scale: self.scale.unwrap_or(base.scale),
            relief: self.relief.unwrap_or(base.relief),
            coverage: self.coverage.unwrap_or(base.coverage),
            caps: self.caps.unwrap_or(base.caps),
            palette: self.palette.unwrap_or(base.palette),
            ..base
        };
        planet.validate().map_err(|e| invalid(e.to_string()))?;
        Ok(planet)
    }
}
