//! Storage of a planet node (format versions 8 to 10).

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
    /// Version 9.
    #[serde(default)]
    atmosphere: Option<f32>,
    #[serde(default)]
    atmosphere_color: Option<[f32; 3]>,
    #[serde(default)]
    clouds: Option<f32>,
    #[serde(default)]
    city_lights: Option<f32>,
    /// Version 10 (with the `moon` kind).
    #[serde(default)]
    ring: Option<f32>,
    #[serde(default)]
    ring_inner: Option<f32>,
    #[serde(default)]
    ring_outer: Option<f32>,
    #[serde(default)]
    ring_color: Option<[f32; 3]>,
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
            atmosphere: Some(p.atmosphere),
            atmosphere_color: Some(p.atmosphere_color),
            clouds: Some(p.clouds),
            city_lights: Some(p.city_lights),
            ring: Some(p.ring),
            ring_inner: Some(p.ring_inner),
            ring_outer: Some(p.ring_outer),
            ring_color: Some(p.ring_color),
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
            atmosphere: self.atmosphere.unwrap_or(base.atmosphere),
            atmosphere_color: self.atmosphere_color.unwrap_or(base.atmosphere_color),
            clouds: self.clouds.unwrap_or(base.clouds),
            city_lights: self.city_lights.unwrap_or(base.city_lights),
            ring: self.ring.unwrap_or(base.ring),
            ring_inner: self.ring_inner.unwrap_or(base.ring_inner),
            ring_outer: self.ring_outer.unwrap_or(base.ring_outer),
            ring_color: self.ring_color.unwrap_or(base.ring_color),
            ..base
        };
        planet.validate().map_err(|e| invalid(e.to_string()))?;
        Ok(planet)
    }
}
