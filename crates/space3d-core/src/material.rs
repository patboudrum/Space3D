//! Basic materials: a library of named surface looks that objects and faces refer to by id.
//!
//! The library lives in the [`Scene`](crate::Scene); a node points at a material for the whole
//! object and may override it face by face. Parameters are the minimum a real-time viewport and
//! a later path tracer both understand: a metallic / roughness PBR model (base colour, metallic,
//! roughness, specular level, clear coat) plus emission. Ready-made looks live in
//! [`material_presets`](crate::material_presets); procedural hull layers are a [`Hull`] block and
//! the lit areas of the emission an [`EmissionMap`].

use crate::emission_map::EmissionMap;
use crate::hull::Hull;
use crate::image_library::ImageId;
use crate::scene::{NodeId, SceneError};

/// Stable identifier of a material. Ids are never reused within a scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MaterialId(u32);

impl MaterialId {
    /// The raw numeric value (for serialisation).
    pub fn raw(self) -> u32 {
        self.0
    }

    /// Rebuilds an id read from a project file.
    pub(crate) fn from_raw(raw: u32) -> Self {
        Self(raw)
    }
}

/// Most materials a scene may hold.
pub const MAX_MATERIALS: usize = 4096;
/// Longest material name, in characters.
pub const MAX_MATERIAL_NAME: usize = 120;
/// Largest emission strength.
pub const MAX_EMISSION_STRENGTH: f32 = 1000.0;
/// Range of the UV scale (checker cells per local unit).
pub const UV_SCALE_RANGE: std::ops::RangeInclusive<f32> = 0.001..=1000.0;

/// Specular level of a plain dielectric (F0 = 4 %).
pub const DEFAULT_SPECULAR: f32 = 0.5;
/// Clear coat roughness of a new material.
pub const DEFAULT_COAT_ROUGHNESS: f32 = 0.1;

/// A surface look.
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    /// Display name (not required to be unique).
    pub name: String,
    /// Linear RGB base colour, each channel in `0..=1`.
    pub base_color: [f32; 3],
    /// 0 = dielectric (plastic, paint), 1 = metal.
    pub metallic: f32,
    /// 0 = mirror-like, 1 = fully rough.
    pub roughness: f32,
    /// Linear RGB emitted colour, each channel in `0..=1`.
    pub emission: [f32; 3],
    /// Multiplier of `emission` (`0..=`[`MAX_EMISSION_STRENGTH`]).
    pub emission_strength: f32,
    /// Reflectance of dielectrics at normal incidence: `0.08 * specular`, so the default 0.5 is
    /// the usual 4 % (`0..=1`; ignored by pure metals, which reflect their base colour).
    pub specular: f32,
    /// Strength of a glossy clear coat over the surface (lacquer, car paint), `0..=1`.
    pub clearcoat: f32,
    /// Roughness of the clear coat, `0..=1`.
    pub clearcoat_roughness: f32,
    /// Which parts of the surface glow (uniform by default).
    pub emission_map: EmissionMap,
    /// Procedural hull plating, wear and dirt (off by default).
    pub hull: Hull,
    /// Image the base colour is multiplied by, on the object's UVs (none by default); it must be
    /// in the scene's image library, which the commands and the project reader check.
    pub base_map: Option<ImageId>,
    /// Show a test checkerboard on the object's triplanar UVs instead of a plain colour.
    pub checker: bool,
    /// Checker cells per UV unit, which are local units of the object ([`UV_SCALE_RANGE`]).
    pub uv_scale: f32,
}

impl Material {
    /// A neutral grey-blue dielectric, not emissive.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            base_color: [0.34, 0.40, 0.53],
            metallic: 0.0,
            roughness: 0.6,
            emission: [0.0; 3],
            emission_strength: 1.0,
            specular: DEFAULT_SPECULAR,
            clearcoat: 0.0,
            clearcoat_roughness: DEFAULT_COAT_ROUGHNESS,
            emission_map: EmissionMap::SOLID,
            hull: Hull::OFF,
            base_map: None,
            checker: false,
            uv_scale: 1.0,
        }
    }

    /// Checks every field against its documented range (and rejects NaN / infinity).
    pub fn validate(&self) -> Result<(), String> {
        let unit = |v: f32| (0.0..=1.0).contains(&v);
        if self.name.chars().count() > MAX_MATERIAL_NAME {
            return Err(format!("name longer than {MAX_MATERIAL_NAME} characters"));
        }
        if !self.base_color.iter().copied().all(unit) {
            return Err("base colour channels must be in 0..1".into());
        }
        if !self.emission.iter().copied().all(unit) {
            return Err("emission colour channels must be in 0..1".into());
        }
        if !unit(self.metallic) || !unit(self.roughness) {
            return Err("metallic and roughness must be in 0..1".into());
        }
        if !unit(self.specular) || !unit(self.clearcoat) || !unit(self.clearcoat_roughness) {
            return Err("specular, clear coat and clear coat roughness must be in 0..1".into());
        }
        self.hull.validate()?;
        self.emission_map.validate()?;
        if !(0.0..=MAX_EMISSION_STRENGTH).contains(&self.emission_strength) {
            return Err(format!(
                "emission strength must be in 0..{MAX_EMISSION_STRENGTH}"
            ));
        }
        if !UV_SCALE_RANGE.contains(&self.uv_scale) {
            return Err(format!(
                "UV scale must be in {}..{}",
                UV_SCALE_RANGE.start(),
                UV_SCALE_RANGE.end()
            ));
        }
        Ok(())
    }
}

/// What a material is assigned to: a whole mesh node, or one face of its **base** mesh (the mesh
/// before modifiers; copies made by a modifier share the material of their source face).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterialTarget {
    /// The mesh node.
    pub node: NodeId,
    /// `None` = the whole object, `Some(face)` = one face override.
    pub face: Option<u32>,
}

impl MaterialTarget {
    /// The whole of `node`.
    pub fn object(node: NodeId) -> Self {
        Self { node, face: None }
    }

    /// One face of `node`'s base mesh.
    pub fn face(node: NodeId, face: u32) -> Self {
        Self {
            node,
            face: Some(face),
        }
    }
}

pub(crate) fn invalid(reason: String) -> SceneError {
    SceneError::InvalidMaterial(reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_material_is_valid() {
        assert_eq!(Material::new("m").validate(), Ok(()));
    }

    #[test]
    fn out_of_range_and_non_finite_values_are_refused() {
        type Change = Box<dyn Fn(&mut Material)>;
        let bad: Vec<Change> = vec![
            Box::new(|m| m.base_color[1] = 1.5),
            Box::new(|m| m.base_color[0] = f32::NAN),
            Box::new(|m| m.emission[2] = -0.1),
            Box::new(|m| m.metallic = 2.0),
            Box::new(|m| m.roughness = f32::INFINITY),
            Box::new(|m| m.emission_strength = -1.0),
            Box::new(|m| m.emission_strength = 1.0e9),
            Box::new(|m| m.specular = 1.2),
            Box::new(|m| m.clearcoat = f32::NAN),
            Box::new(|m| m.clearcoat_roughness = -0.5),
            Box::new(|m| m.hull.wear = 2.0),
            Box::new(|m| m.emission_map.fill = 0.0),
            Box::new(|m| m.uv_scale = 0.0),
            Box::new(|m| m.uv_scale = f32::NAN),
            Box::new(|m| m.name = "x".repeat(MAX_MATERIAL_NAME + 1)),
        ];
        for (i, change) in bad.iter().enumerate() {
            let mut m = Material::new("m");
            change(&mut m);
            assert!(m.validate().is_err(), "case {i} was accepted");
        }
    }
}
