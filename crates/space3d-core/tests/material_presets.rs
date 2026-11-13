//! Material presets and the PBR fields (specular, clear coat) in the project format (v12).

use std::collections::HashSet;

use serde_json::{Value, json};
use space3d_core::{
    AddMaterial, History, PRESETS, PresetCategory, Scene, preset, presets_in, scene_from_json,
    scene_to_json,
};

#[test]
fn every_preset_builds_a_valid_material_and_ids_are_unique() {
    let mut seen = HashSet::new();
    for p in PRESETS {
        assert!(seen.insert(p.id), "duplicate id {}", p.id);
        assert_eq!(p.material(p.id).validate(), Ok(()), "{}", p.id);
        assert!(
            p.id.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
            "{}",
            p.id
        );
    }
    assert!(PRESETS.len() >= 20);
}

#[test]
fn the_categories_have_the_expected_character() {
    let count = |c| presets_in(c).count();
    for category in PresetCategory::ALL {
        assert!(count(category) >= 3, "{category:?}");
    }
    assert_eq!(
        PresetCategory::ALL.iter().map(|&c| count(c)).sum::<usize>(),
        PRESETS.len()
    );
    assert!(presets_in(PresetCategory::Metal).all(|p| p.metallic == 1.0 && p.clearcoat == 0.0));
    assert!(presets_in(PresetCategory::Paint).all(|p| p.metallic == 0.0));
    assert!(presets_in(PresetCategory::Emissive).all(|p| p.emission.iter().any(|&c| c > 0.5)));
    // Only light sources and lit windows glow, and a metal is never darker than a quarter reflectance.
    let glowing = |p: &&space3d_core::MaterialPreset| p.emission.iter().any(|&c| c > 0.0);
    assert!(PRESETS.iter().filter(glowing).all(|p| matches!(
        p.category,
        PresetCategory::Emissive | PresetCategory::Windows
    )));
    assert!(presets_in(PresetCategory::Metal).all(|p| p.base_color.iter().sum::<f32>() > 0.5));
}

#[test]
fn a_preset_is_found_by_id_and_unknown_ids_are_not() {
    let gold = preset("gold").unwrap();
    assert!(
        gold.base_color[0] > gold.base_color[2] * 2.0,
        "gold is warm"
    );
    assert!(preset("unobtainium").is_none());
}

#[test]
fn a_material_made_from_a_preset_is_independent_and_undoable() {
    let mut scene = Scene::new();
    let mut history = History::default();
    let id = scene.allocate_material_id();
    let material = preset("lacquer-red").unwrap().material("Ma peinture");
    history
        .execute(&mut scene, AddMaterial::new(id, material.clone()))
        .unwrap();
    assert_eq!(scene.material(id), Some(&material));
    assert_eq!(material.name, "Ma peinture");
    assert!(material.clearcoat > 0.5);
    history.undo(&mut scene).unwrap();
    assert_eq!(scene.material_count(), 0);
}

#[test]
fn pbr_fields_round_trip_in_the_project_file() {
    let mut scene = Scene::new();
    let mut history = History::default();
    for p in PRESETS {
        let id = scene.allocate_material_id();
        let mut m = p.material(p.id);
        m.specular = 0.7;
        history
            .execute(&mut scene, AddMaterial::new(id, m))
            .unwrap();
    }
    let text = scene_to_json(&scene).unwrap();
    let loaded = scene_from_json(&text).unwrap();
    assert_eq!(loaded, scene);
    assert_eq!(scene_to_json(&loaded).unwrap(), text);
}

#[test]
fn a_version_11_material_loads_as_a_plain_dielectric() {
    let mut scene = Scene::new();
    let id = scene.allocate_material_id();
    History::default()
        .execute(
            &mut scene,
            AddMaterial::new(id, preset("steel").unwrap().material("Acier")),
        )
        .unwrap();
    let mut doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    doc["version"] = json!(11);
    let entry = doc["scene"]["materials"][0].as_object_mut().unwrap();
    for field in ["specular", "clearcoat", "clearcoat_roughness"] {
        assert!(entry.remove(field).is_some(), "{field} is written");
    }
    let loaded = scene_from_json(&doc.to_string()).unwrap();
    let m = loaded.materials().next().unwrap().1;
    assert_eq!(
        (m.specular, m.clearcoat, m.clearcoat_roughness),
        (0.5, 0.0, 0.1)
    );
    assert_eq!(m.metallic, 1.0, "the rest is untouched");
}

#[test]
fn out_of_range_pbr_fields_in_a_file_are_refused() {
    let mut scene = Scene::new();
    let id = scene.allocate_material_id();
    History::default()
        .execute(
            &mut scene,
            AddMaterial::new(id, preset("gold").unwrap().material("Or")),
        )
        .unwrap();
    let good: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    for (field, value) in [
        ("specular", 3.0),
        ("clearcoat", -1.0),
        ("clearcoat_roughness", 9.0),
    ] {
        let mut doc = good.clone();
        doc["scene"]["materials"][0][field] = json!(value);
        assert!(scene_from_json(&doc.to_string()).is_err(), "{field}");
    }
}

/// Writes a demo project (one ball per preset, one row per category) to `$SPACE3D_DEMO_OUT`:
/// `SPACE3D_DEMO_OUT=/tmp/presets.s3d cargo test -p space3d-core --test material_presets -- --ignored`.
#[test]
#[ignore = "writes a file"]
fn write_the_demo_project() {
    use glam::DVec3;
    use space3d_core::{AddNode, MaterialTarget, NodeKind, PrimitiveKind, Transform};
    let Some(out) = std::env::var_os("SPACE3D_DEMO_OUT") else {
        return;
    };
    let (mut scene, mut history) = (Scene::new(), History::default());
    for (row, category) in PresetCategory::ALL.into_iter().enumerate() {
        for (col, p) in presets_in(category).enumerate() {
            let node = scene.allocate_id();
            let add = AddNode::new(node, p.id, NodeKind::Mesh(PrimitiveKind::Sphere))
                .with_transform(Transform {
                    translation: DVec3::new(col as f64 * 0.8 - 3.2, 0.4, row as f64 * 0.8 - 1.2),
                    scale: DVec3::splat(0.38),
                    ..Transform::IDENTITY
                });
            history.execute(&mut scene, add).unwrap();
            let id = scene.allocate_material_id();
            let add =
                AddMaterial::new(id, p.material(p.id)).assigned_to(MaterialTarget::object(node));
            history.execute(&mut scene, add).unwrap();
        }
    }
    std::fs::write(out, scene_to_json(&scene).unwrap()).unwrap();
}
