//! The emission map of materials: presets, undo, and the project format (v14).

use serde_json::{Value, json};
use space3d_core::{
    AddMaterial, EmissionMap, EmissionPattern, History, PRESETS, PresetCategory, Scene,
    SetMaterial, preset, presets_in, scene_from_json, scene_to_json,
};

fn scene_with(id: &str) -> (Scene, History, space3d_core::MaterialId) {
    let mut scene = Scene::new();
    let mut history = History::default();
    let mat = scene.allocate_material_id();
    let add = AddMaterial::new(mat, preset(id).unwrap().material(id));
    history.execute(&mut scene, add).unwrap();
    (scene, history, mat)
}

#[test]
fn only_the_window_presets_cut_their_emission() {
    for p in PRESETS {
        let is_windows = p.category == PresetCategory::Windows;
        assert_eq!(p.emission_map.is_active(), is_windows, "{}", p.id);
        assert_eq!(p.material(p.id).emission_map, p.emission_map);
        assert_eq!(p.emission_map.validate(), Ok(()), "{}", p.id);
        if is_windows {
            assert!(p.emission_strength > 0.0, "{} must glow", p.id);
        }
    }
    assert!(presets_in(PresetCategory::Windows).count() >= 5);
    // The orange window bands of the roadmap.
    let orange = preset("windows-orange").unwrap();
    assert_eq!(orange.emission_map.pattern, EmissionPattern::Windows);
    assert!(orange.emission[0] > orange.emission[1] && orange.emission[1] > orange.emission[2]);
    let strip = preset("strip-orange").unwrap();
    assert_eq!(strip.emission_map.pattern, EmissionPattern::Bands);
}

#[test]
fn an_emission_map_edit_is_one_undoable_step() {
    let (mut scene, mut history, id) = scene_with("windows-orange");
    let mut edited = scene.material(id).unwrap().clone();
    edited.emission_map.lit = 0.2;
    edited.emission_map.pattern = EmissionPattern::Bands;
    history
        .execute(&mut scene, SetMaterial::new(id, edited))
        .unwrap();
    assert_eq!(scene.material(id).unwrap().emission_map.lit, 0.2);
    history.undo(&mut scene).unwrap();
    let back = scene.material(id).unwrap().emission_map;
    assert_eq!(back, preset("windows-orange").unwrap().emission_map);
}

#[test]
fn an_invalid_emission_map_is_refused_without_a_trace() {
    let (mut scene, mut history, id) = scene_with("windows-orange");
    let before = scene.material(id).unwrap().clone();
    let mut bad = before.clone();
    bad.emission_map.cell_size = 0.0;
    assert!(
        history
            .execute(&mut scene, SetMaterial::new(id, bad))
            .is_err()
    );
    assert_eq!(scene.material(id), Some(&before));
}

#[test]
fn emission_maps_round_trip_exactly_in_the_project_file() {
    let mut scene = Scene::new();
    let mut history = History::default();
    for p in presets_in(PresetCategory::Windows) {
        let id = scene.allocate_material_id();
        let mut m = p.material(p.id);
        m.emission_map.seed = 123_456;
        m.emission_map.cell_size = 0.37;
        history
            .execute(&mut scene, AddMaterial::new(id, m))
            .unwrap();
    }
    let text = scene_to_json(&scene).unwrap();
    assert!(text.contains("\"emission_map\""));
    let loaded = scene_from_json(&text).unwrap();
    assert_eq!(loaded, scene);
    assert_eq!(scene_to_json(&loaded).unwrap(), text);
}

#[test]
fn a_version_13_material_loads_with_a_uniform_glow() {
    let (scene, _, _) = scene_with("windows-warm-dense");
    let mut doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    doc["version"] = json!(13);
    let entry = doc["scene"]["materials"][0].as_object_mut().unwrap();
    assert!(entry.remove("emission_map").is_some(), "the map is written");
    let loaded = scene_from_json(&doc.to_string()).unwrap();
    let m = loaded.materials().next().unwrap().1;
    assert_eq!(m.emission_map, EmissionMap::SOLID);
    assert_eq!(m.emission_strength, 3.0, "the rest is untouched");
}

#[test]
fn bad_emission_map_fields_in_a_file_are_refused() {
    let (scene, _, _) = scene_with("strip-cyan");
    let good: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    for (field, value) in [
        ("pattern", json!("lasers")),
        ("lit", json!(2.0)),
        ("fill", json!(0.0)),
        ("aspect", json!(50.0)),
        ("cell_size", json!(0.0)),
        ("seed", json!(4_000_000_000_u32)),
    ] {
        let mut doc = good.clone();
        doc["scene"]["materials"][0]["emission_map"][field] = value;
        assert!(scene_from_json(&doc.to_string()).is_err(), "{field}");
    }
}

/// Writes a demo project (one box per window preset, cells of 0.25) to `$SPACE3D_DEMO_OUT`:
/// `SPACE3D_DEMO_OUT=/tmp/fenetres.s3d cargo test -p space3d-core --test emission_map -- --ignored`.
#[test]
#[ignore = "writes a file"]
fn write_the_demo_project() {
    use glam::DVec3;
    use space3d_core::{AddNode, MaterialTarget, NodeKind, PrimitiveKind, Transform};
    let Some(out) = std::env::var_os("SPACE3D_DEMO_OUT") else {
        return;
    };
    let (mut scene, mut history) = (Scene::new(), History::default());
    for (col, p) in presets_in(PresetCategory::Windows).enumerate() {
        let node = scene.allocate_id();
        let add = AddNode::new(node, p.id, NodeKind::Mesh(PrimitiveKind::Cube)).with_transform(
            Transform {
                translation: DVec3::new(col as f64 * 1.5 - 3.0, 0.7, 0.0),
                scale: DVec3::new(0.7, 0.7, 0.7),
                ..Transform::IDENTITY
            },
        );
        history.execute(&mut scene, add).unwrap();
        let id = scene.allocate_material_id();
        let mut m = p.material(p.id);
        m.emission_map.cell_size = 0.25;
        let add = AddMaterial::new(id, m).assigned_to(MaterialTarget::object(node));
        history.execute(&mut scene, add).unwrap();
    }
    std::fs::write(out, scene_to_json(&scene).unwrap()).unwrap();
}
