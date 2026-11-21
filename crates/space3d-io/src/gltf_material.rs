//! Materials in glTF 2.0: the scene's [`Material`] and `pbrMetallicRoughness`.
//!
//! What travels: base colour, metallic, roughness, emission (`emissiveFactor`, strength through
//! `KHR_materials_emissive_strength`), specular level (`KHR_materials_specular`) and clear coat
//! (`KHR_materials_clearcoat`). The procedural parts (hull layers, emission map, UV checker) do
//! not: glTF has no equivalent. The base colour map is added by the exporter (`gltf_texture`).

use std::collections::BTreeSet;

use serde_json::{Value, json};
use space3d_core::{MAX_EMISSION_STRENGTH, MAX_MATERIAL_NAME, Material};

pub(crate) const EMISSIVE_STRENGTH: &str = "KHR_materials_emissive_strength";
pub(crate) const SPECULAR: &str = "KHR_materials_specular";
pub(crate) const CLEARCOAT: &str = "KHR_materials_clearcoat";

/// The glTF material for `material`. The extensions it needed are added to `used`.
pub(crate) fn to_json(material: &Material, used: &mut BTreeSet<&'static str>) -> Value {
    let mut out = json!({
        "name": material.name,
        "pbrMetallicRoughness": {
            "baseColorFactor": [
                material.base_color[0], material.base_color[1], material.base_color[2], 1.0,
            ],
            "metallicFactor": material.metallic,
            "roughnessFactor": material.roughness,
        },
    });
    let mut extensions = serde_json::Map::new();
    if material.emission != [0.0; 3] {
        out["emissiveFactor"] = json!(material.emission);
        if material.emission_strength != 1.0 {
            extensions.insert(
                EMISSIVE_STRENGTH.into(),
                json!({ "emissiveStrength": material.emission_strength }),
            );
            used.insert(EMISSIVE_STRENGTH);
        }
    }
    // glTF's default specular (1) is the scene's default level (0.5): the factor is twice it.
    if material.specular != 0.5 {
        extensions.insert(
            SPECULAR.into(),
            json!({ "specularFactor": material.specular * 2.0 }),
        );
        used.insert(SPECULAR);
    }
    if material.clearcoat > 0.0 {
        extensions.insert(
            CLEARCOAT.into(),
            json!({
                "clearcoatFactor": material.clearcoat,
                "clearcoatRoughnessFactor": material.clearcoat_roughness,
            }),
        );
        used.insert(CLEARCOAT);
    }
    if !extensions.is_empty() {
        out["extensions"] = Value::Object(extensions);
    }
    out
}

/// A number in `0..=1`; anything else (a hostile file can say anything) is clamped.
fn unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn factor(extension: Option<&Value>, key: &str, default: f32) -> f32 {
    extension
        .and_then(|e| e.get(key))
        .and_then(Value::as_f64)
        .map_or(default, |v| v as f32)
}

/// The scene material for a glTF one: always valid (values are clamped).
pub(crate) fn from_gltf(source: &gltf::Material, fallback_name: &str) -> Material {
    let name: String = source
        .name()
        .filter(|n| !n.is_empty())
        .unwrap_or(fallback_name)
        .chars()
        .take(MAX_MATERIAL_NAME)
        .collect();
    let mut material = Material::new(name);
    let pbr = source.pbr_metallic_roughness();
    let color = pbr.base_color_factor();
    material.base_color = [unit(color[0]), unit(color[1]), unit(color[2])];
    material.metallic = unit(pbr.metallic_factor());
    material.roughness = unit(pbr.roughness_factor());
    material.emission = source.emissive_factor().map(unit);
    let strength = factor(
        source.extension_value(EMISSIVE_STRENGTH),
        "emissiveStrength",
        1.0,
    );
    material.emission_strength = if strength.is_finite() {
        strength.clamp(0.0, MAX_EMISSION_STRENGTH)
    } else {
        1.0
    };
    let specular = factor(source.extension_value(SPECULAR), "specularFactor", 1.0);
    material.specular = unit(specular / 2.0);
    if let Some(coat) = source.extension_value(CLEARCOAT) {
        material.clearcoat = unit(factor(Some(coat), "clearcoatFactor", 0.0));
        material.clearcoat_roughness = unit(factor(Some(coat), "clearcoatRoughnessFactor", 0.0));
    }
    material
}

/// Which material goes where, once the faces of a mesh are known.
///
/// `per_face[i]` is the material of face `i` (`None` = the default look). The object takes a
/// material only if **every** face has one and they agree on the most frequent; otherwise the
/// object has none and the faces that have one are overridden individually, so the result is
/// exact either way.
pub(crate) fn assign(per_face: &[Option<usize>]) -> (Option<usize>, Vec<(u32, usize)>) {
    if per_face.iter().all(Option::is_none) {
        return (None, Vec::new());
    }
    let mut counts = std::collections::BTreeMap::<usize, usize>::new();
    for &m in per_face.iter().flatten() {
        *counts.entry(m).or_default() += 1;
    }
    // Most frequent; ties go to the lowest index (the map is ordered).
    let common = counts
        .iter()
        .fold(None, |best: Option<(usize, usize)>, (&m, &n)| match best {
            Some((_, bn)) if bn >= n => best,
            _ => Some((m, n)),
        })
        .map(|(m, _)| m);
    let object = if per_face.iter().all(Option::is_some) {
        common
    } else {
        None
    };
    let overrides = per_face
        .iter()
        .enumerate()
        .filter_map(|(face, &m)| m.filter(|&m| Some(m) != object).map(|m| (face as u32, m)))
        .collect();
    (object, overrides)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_object_takes_the_most_common_material_only_if_every_face_has_one() {
        assert_eq!(assign(&[None, None]), (None, vec![]));
        assert_eq!(assign(&[Some(2), Some(2)]), (Some(2), vec![]));
        assert_eq!(
            assign(&[Some(1), Some(0), Some(0)]),
            (Some(0), vec![(0, 1)])
        );
        assert_eq!(
            assign(&[Some(1), None, Some(1)]),
            (None, vec![(0, 1), (2, 1)]),
            "a face without material cannot be expressed as an override"
        );
        assert_eq!(
            assign(&[Some(3), Some(1)]),
            (Some(1), vec![(0, 3)]),
            "ties: lowest"
        );
    }

    #[test]
    fn a_default_material_writes_no_extension() {
        let mut used = BTreeSet::new();
        let json = to_json(&Material::new("m"), &mut used);
        assert!(used.is_empty());
        assert!(json.get("extensions").is_none() && json.get("emissiveFactor").is_none());
    }
}
