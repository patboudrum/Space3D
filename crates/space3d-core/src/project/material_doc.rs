//! On-disk form of the material library and of material assignments (format version 4).

use serde::{Deserialize, Serialize};

use super::ProjectError;
use crate::emission_map::{EmissionMap, EmissionPattern};
use crate::hull::Hull;
use crate::image_library::ImageId;
use crate::material::{DEFAULT_COAT_ROUGHNESS, DEFAULT_SPECULAR, Material, MaterialId};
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
    /// Format version 12; older files hold a plain dielectric without coat.
    #[serde(default = "default_specular")]
    specular: f32,
    #[serde(default)]
    clearcoat: f32,
    #[serde(default = "default_coat_roughness")]
    clearcoat_roughness: f32,
    /// Format version 13; older files have no procedural hull layers.
    #[serde(default)]
    hull: HullDoc,
    /// Format version 14; older files glow uniformly.
    #[serde(default)]
    emission_map: EmissionMapDoc,
    /// Format version 31; older files have no image on their materials.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    base_map: Option<u32>,
    checker: bool,
    uv_scale: f32,
}

/// The emission map block of a material.
#[derive(Serialize, Deserialize)]
struct EmissionMapDoc {
    pattern: String,
    cell_size: f32,
    aspect: f32,
    fill: f32,
    lit: f32,
    variation: f32,
    seed: u32,
}

impl Default for EmissionMapDoc {
    fn default() -> Self {
        EmissionMap::SOLID.into()
    }
}

impl From<EmissionMap> for EmissionMapDoc {
    fn from(e: EmissionMap) -> Self {
        Self {
            pattern: e.pattern.id().into(),
            cell_size: e.cell_size,
            aspect: e.aspect,
            fill: e.fill,
            lit: e.lit,
            variation: e.variation,
            seed: e.seed,
        }
    }
}

impl EmissionMapDoc {
    fn to_map(&self) -> Result<EmissionMap, String> {
        let pattern = EmissionPattern::from_id(&self.pattern)
            .ok_or_else(|| format!("unknown emission pattern {:?}", self.pattern))?;
        Ok(EmissionMap {
            pattern,
            cell_size: self.cell_size,
            aspect: self.aspect,
            fill: self.fill,
            lit: self.lit,
            variation: self.variation,
            seed: self.seed,
        })
    }
}

/// The procedural hull block of a material.
#[derive(Serialize, Deserialize)]
struct HullDoc {
    plates: f32,
    plate_size: f32,
    line_width: f32,
    variation: f32,
    wear: f32,
    dirt: f32,
    seed: u32,
}

impl Default for HullDoc {
    fn default() -> Self {
        Hull::OFF.into()
    }
}

impl From<Hull> for HullDoc {
    fn from(h: Hull) -> Self {
        Self {
            plates: h.plates,
            plate_size: h.plate_size,
            line_width: h.line_width,
            variation: h.variation,
            wear: h.wear,
            dirt: h.dirt,
            seed: h.seed,
        }
    }
}

impl From<&HullDoc> for Hull {
    fn from(h: &HullDoc) -> Self {
        Self {
            plates: h.plates,
            plate_size: h.plate_size,
            line_width: h.line_width,
            variation: h.variation,
            wear: h.wear,
            dirt: h.dirt,
            seed: h.seed,
        }
    }
}

fn default_specular() -> f32 {
    DEFAULT_SPECULAR
}

fn default_coat_roughness() -> f32 {
    DEFAULT_COAT_ROUGHNESS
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
                    specular: m.specular,
                    clearcoat: m.clearcoat,
                    clearcoat_roughness: m.clearcoat_roughness,
                    emission_map: m.emission_map.into(),
                    hull: m.hull.into(),
                    base_map: m.base_map.map(ImageId::raw),
                    checker: m.checker,
                    uv_scale: m.uv_scale,
                })
            })
            .collect()
    }

    pub(super) fn to_material(&self) -> Result<(MaterialId, Material), ProjectError> {
        let emission_map = self.emission_map.to_map().map_err(|reason| {
            ProjectError::Invalid(format!("material {} is invalid: {reason}", self.id))
        })?;
        let material = Material {
            name: self.name.clone(),
            base_color: self.base_color,
            metallic: self.metallic,
            roughness: self.roughness,
            emission: self.emission,
            emission_strength: self.emission_strength,
            specular: self.specular,
            clearcoat: self.clearcoat,
            clearcoat_roughness: self.clearcoat_roughness,
            emission_map,
            hull: (&self.hull).into(),
            base_map: self.base_map.map(ImageId::from_raw),
            checker: self.checker,
            uv_scale: self.uv_scale,
        };
        material.validate().map_err(|reason| {
            ProjectError::Invalid(format!("material {} is invalid: {reason}", self.id))
        })?;
        Ok((MaterialId::from_raw(self.id), material))
    }
}
