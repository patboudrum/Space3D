//! Storage of the lights and of the camera lens (format version 15).

use serde::{Deserialize, Serialize};
use space3d_spacekit::{LensParams, LightKind, LightParams};

use super::ProjectError;

/// A light as written in the file. Every field but the kind has a default (those of its kind),
/// so a file written before a setting existed still loads.
#[derive(Serialize, Deserialize)]
pub(super) struct LightDoc {
    kind: String,
    #[serde(default)]
    color: Option<[f32; 3]>,
    #[serde(default)]
    intensity: Option<f32>,
    #[serde(default)]
    size: Option<f32>,
    #[serde(default)]
    height: Option<f32>,
}

impl LightDoc {
    pub(super) fn from_light(l: &LightParams) -> Self {
        Self {
            kind: l.kind.id().to_owned(),
            color: Some(l.color),
            intensity: Some(l.intensity),
            size: Some(l.size),
            height: Some(l.height),
        }
    }

    /// The parameters, refused if the kind is unknown or a value is out of range.
    pub(super) fn to_light(&self, node: u64) -> Result<LightParams, ProjectError> {
        let kind = LightKind::from_id(&self.kind).ok_or_else(|| {
            ProjectError::Invalid(format!(
                "node {node} has unknown light kind `{}`",
                self.kind
            ))
        })?;
        let base = LightParams::new(kind);
        let light = LightParams {
            kind,
            color: self.color.unwrap_or(base.color),
            intensity: self.intensity.unwrap_or(base.intensity),
            size: self.size.unwrap_or(base.size),
            height: self.height.unwrap_or(base.height),
        };
        light
            .validate()
            .map_err(|e| ProjectError::Invalid(format!("node {node}: {e}")))?;
        Ok(light)
    }
}

/// The lens as written in the file; every field has a default.
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct LensDoc {
    focal_mm: f32,
    f_stop: f32,
    focus_distance: f64,
    auto_focus: bool,
    dof: bool,
}

impl Default for LensDoc {
    fn default() -> Self {
        Self::from_lens(&LensParams::default())
    }
}

impl LensDoc {
    pub(super) fn from_lens(l: &LensParams) -> Self {
        Self {
            focal_mm: l.focal_mm,
            f_stop: l.f_stop,
            focus_distance: l.focus_distance,
            auto_focus: l.auto_focus,
            dof: l.dof,
        }
    }

    /// The parameters, refused if a value is out of range (a hand-edited file).
    pub(super) fn to_lens(&self) -> Result<LensParams, ProjectError> {
        let lens = LensParams {
            focal_mm: self.focal_mm,
            f_stop: self.f_stop,
            focus_distance: self.focus_distance,
            auto_focus: self.auto_focus,
            dof: self.dof,
        };
        lens.validate()
            .map_err(|e| ProjectError::Invalid(e.to_string()))?;
        Ok(lens)
    }
}
