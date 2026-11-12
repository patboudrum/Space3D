//! On-disk form of the material library and of material assignments (format version 4).

use serde::{Deserialize, Serialize};

use super::ProjectError;
use crate::material::{Material, MaterialId};
use crate::scene::Scene;

/// One material of the library.
#[derive(Serialize, Deserialize)]
pub(super) struct MaterialDoc {
    id: u32,
    name: String,
    base_color: [f32; 3],
    metallic: f32,
    roughness: f32,
    emission: [f32; 3],
    emission_strength: f32,
    checker: bool,
    uv_scale: f32,
}

impl MaterialDoc {
    /// Every material of `scene`; refuses one holding a value JSON cannot represent.
    pub(super) fn all(scene: &Scene) -> Result<Vec<Self>, ProjectError> {
        scene
            .materials()
            .map(|(id, m)| {
                m.validate().map_err(|reason| {
                    ProjectError::Invalid(format!("material {} is invalid: {reason}", id.raw()))
                })?;
                Ok(Self {
                    id: id.raw(),
                    name: m.name.clone(),
                    base_color: m.base_color,
                    metallic: m.metallic,
                    roughness: m.roughness,
                    emission: m.emission,
                    emission_strength: m.emission_strength,
                    checker: m.checker,
                    uv_scale: m.uv_scale,
                })
            })
            .collect()
    }

    pub(super) fn to_material(&self) -> Result<(MaterialId, Material), ProjectError> {
        let material = Material {
            name: self.name.clone(),
            base_color: self.base_color,
            metallic: self.metallic,
            roughness: self.roughness,
            emission: self.emission,
            emission_strength: self.emission_strength,
            checker: self.checker,
            uv_scale: self.uv_scale,
        };
        material.validate().map_err(|reason| {
            ProjectError::Invalid(format!("material {} is invalid: {reason}", self.id))
        })?;
        Ok((MaterialId::from_raw(self.id), material))
    }
}
