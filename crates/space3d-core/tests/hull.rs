//! The procedural hull block of materials: presets, undo, and the project format (v13).

use serde_json::{Value, json};
use space3d_core::{
    AddMaterial, History, Hull, PRESETS, PresetCategory, Scene, SetMaterial, preset, presets_in,
    scene_from_json, scene_to_json,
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
fn only_the_hull_presets_carry_procedural_layers() {
    for p in PRESETS {
        let is_hull = p.category == PresetCategory::Hull;
        assert_eq!(p.hull.is_active(), is_hull, "{}", p.id);
        assert_eq!(p.material(p.id).hull, p.hull);
        if !is_hull {
            assert_eq!(p.hull, Hull::OFF, "{}", p.id);
        }
    }
    assert!(presets_in(PresetCategory::Hull).count() >= 5);
    // Worn / dirty looks differ from a clean one.
    let clean = preset("hull-clean-white").unwrap().hull;
    let battered = preset("hull-battle-damaged").unwrap().hull;
    assert!(battered.wear > clean.wear + 0.5 && battered.dirt > clean.dirt + 0.5);
}

#[test]
fn a_hull_edit_is_one_undoable_step() {
    let (mut scene, mut history, id) = scene_with("hull-grey");
    assert!(!scene.material(id).unwrap().hull.is_active());
    let mut edited = scene.material(id).unwrap().clone();
    edited.hull.wear = 0.5;
    history
        .execute(&mut scene, SetMaterial::new(id, edited))
        .unwrap();
    assert_eq!(scene.material(id).unwrap().hull.wear, 0.5);
    history.undo(&mut scene).unwrap();
    assert_eq!(scene.material(id).unwrap().hull, Hull::OFF);
}

#[test]
fn an_invalid_hull_is_refused_without_a_trace() {
    let (mut scene, mut history, id) = scene_with("hull-clean-white");
    let before = scene.material(id).unwrap().clone();
    let mut bad = before.clone();
    bad.hull.plate_size = 0.0;
    assert!(
        history
            .execute(&mut scene, SetMaterial::new(id, bad))
            .is_err()
    );
    assert_eq!(scene.material(id), Some(&before));
}

#[test]
fn hull_settings_round_trip_exactly_in_the_project_file() {
    let mut scene = Scene::new();
    let mut history = History::default();
    for p in presets_in(PresetCategory::Hull) {
        let id = scene.allocate_material_id();
        let mut m = p.material(p.id);
        m.hull.seed = 123_456;
        m.hull.plate_size = 0.37;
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
fn a_version_12_material_loads_without_hull_layers() {
    let (scene, _, _) = scene_with("hull-military-grey");
    let mut doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    doc["version"] = json!(12);
    let entry = doc["scene"]["materials"][0].as_object_mut().unwrap();
    assert!(entry.remove("hull").is_some(), "hull is written");
    let loaded = scene_from_json(&doc.to_string()).unwrap();
    let m = loaded.materials().next().unwrap().1;
    assert_eq!(m.hull, Hull::OFF);
    assert_eq!(m.roughness, 0.55, "the rest is untouched");
}

#[test]
fn out_of_range_hull_fields_in_a_file_are_refused() {
    let (scene, _, _) = scene_with("hull-worn-freighter");
    let good: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    for (field, value) in [
        ("plates", json!(2.0)),
        ("wear", json!(-1.0)),
        ("plate_size", json!(0.0)),
        ("line_width", json!(0.9)),
        ("seed", json!(4_000_000_000_u32)),
    ] {
        let mut doc = good.clone();
        doc["scene"]["materials"][0]["hull"][field] = value;
        assert!(scene_from_json(&doc.to_string()).is_err(), "{field}");
    }
}

/// Writes a demo project (one box per hull preset, plates of 0.5) to `$SPACE3D_DEMO_OUT`:
/// `SPACE3D_DEMO_OUT=/tmp/coques.s3d cargo test -p space3d-core --test hull -- --ignored`.
#[test]
#[ignore = "writes a file"]
fn write_the_demo_project() {
    use glam::DVec3;
    use space3d_core::{AddNode, MaterialTarget, NodeKind, PrimitiveKind, Transform};
    let Some(out) = std::env::var_os("SPACE3D_DEMO_OUT") else {
        return;
    };
    let (mut scene, mut history) = (Scene::new(), History::default());
    for (col, p) in presets_in(PresetCategory::Hull).enumerate() {
        let node = scene.allocate_id();
        let add = AddNode::new(node, p.id, NodeKind::Mesh(PrimitiveKind::Cube)).with_transform(
            Transform {
                translation: DVec3::new(col as f64 * 1.3 - 3.2, 0.6, 0.0),
                scale: DVec3::splat(0.6),
                ..Transform::IDENTITY
            },
        );
        history.execute(&mut scene, add).unwrap();
        let id = scene.allocate_material_id();
        let mut m = p.material(p.id);
        m.hull.plate_size = 0.5;
        m.hull.line_width = 0.05;
        let add = AddMaterial::new(id, m).assigned_to(MaterialTarget::object(node));
        history.execute(&mut scene, add).unwrap();
    }
    std::fs::write(out, scene_to_json(&scene).unwrap()).unwrap();
}
