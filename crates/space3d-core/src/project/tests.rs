//! Round trips, rejection of bad files and the migration chain.

use glam::{DQuat, DVec3};
use serde_json::{Value, json};

use super::*;
use crate::{AddNode, History, RenameNode, SetTransform};

fn add(scene: &mut Scene, history: &mut History, name: &str, parent: Option<NodeId>) -> NodeId {
    let id = scene.allocate_id();
    history
        .execute(
            scene,
            AddNode::new(id, name, NodeKind::Mesh(PrimitiveKind::Cube)).under(parent),
        )
        .unwrap();
    id
}

/// root -> [a -> [a1], b] plus a second root, with awkward numbers and names.
fn sample() -> Scene {
    let mut scene = Scene::new();
    let mut h = History::default();
    let root = add(&mut scene, &mut h, "root \"é\" 🚀", None);
    let a = add(&mut scene, &mut h, "a", Some(root));
    add(&mut scene, &mut h, "a1", Some(a));
    add(&mut scene, &mut h, "b", Some(root));
    let other = add(&mut scene, &mut h, "other", None);
    let transform = Transform {
        translation: DVec3::new(1.0e12 + 0.1, -0.1 / 3.0, f64::MIN_POSITIVE),
        rotation: DQuat::from_xyzw(0.1, 0.2, 0.3, 0.9).normalize(),
        scale: DVec3::new(1.0, 2.5e-9, -3.0),
    };
    h.execute(&mut scene, SetTransform::new(other, transform))
        .unwrap();
    // An undone add leaves a hole in the ids: the counter must survive a reload.
    let ghost = add(&mut scene, &mut h, "ghost", None);
    h.undo(&mut scene).unwrap();
    assert!(!scene.contains(ghost));
    scene
}

fn doc(scene: &Scene) -> Value {
    serde_json::from_str(&scene_to_json(scene).unwrap()).unwrap()
}

#[test]
fn round_trip_is_exact() {
    let scene = sample();
    let text = scene_to_json(&scene).unwrap();
    let loaded = scene_from_json(&text).unwrap();
    assert_eq!(loaded, scene, "nodes, order, transforms and id counter");
    assert_eq!(scene_to_json(&loaded).unwrap(), text, "stable output");
}

#[test]
fn ids_stay_unique_after_reload() {
    let scene = sample();
    let mut loaded = scene_from_json(&scene_to_json(&scene).unwrap()).unwrap();
    let before = loaded.allocate_id();
    let mut original = scene.clone();
    assert_eq!(before, original.allocate_id());
    assert!(!loaded.contains(before));
}

#[test]
fn empty_scene_round_trips() {
    let loaded = scene_from_json(&scene_to_json(&Scene::new()).unwrap()).unwrap();
    assert!(loaded.is_empty());
}

#[test]
fn child_order_is_preserved() {
    let mut scene = sample();
    let mut h = History::default();
    let root = scene.children(None)[0];
    let extra = add(&mut scene, &mut h, "z", Some(root));
    h.execute(&mut scene, RenameNode::new(extra, "first?"))
        .unwrap();
    let loaded = scene_from_json(&scene_to_json(&scene).unwrap()).unwrap();
    assert_eq!(loaded.walk(), scene.walk());
}

#[test]
fn files_carry_format_and_version() {
    let d = doc(&sample());
    assert_eq!(d["format"], PROJECT_FORMAT);
    assert_eq!(d["version"], PROJECT_VERSION);
}

fn parse_with(edit: impl FnOnce(&mut Value)) -> Result<Scene, ProjectError> {
    let mut d = doc(&sample());
    edit(&mut d);
    scene_from_json(&d.to_string())
}

#[test]
fn old_format_is_rejected() {
    // Version 0 (never shipped) stands for any format older than the oldest supported one.
    let err = parse_with(|d| d["version"] = json!(0)).unwrap_err();
    assert_eq!(
        err,
        ProjectError::MissingVersion,
        "0 is not a valid version"
    );
    let mut d = doc(&sample());
    d["version"] = json!(1);
    let err = migrate(&mut d, 5, 3, &[]).unwrap_err();
    assert_eq!(err, ProjectError::TooOld { found: 1, min: 3 });
}

#[test]
fn newer_format_is_rejected() {
    let err = parse_with(|d| d["version"] = json!(PROJECT_VERSION + 1)).unwrap_err();
    assert_eq!(
        err,
        ProjectError::TooNew {
            found: PROJECT_VERSION + 1,
            current: PROJECT_VERSION
        }
    );
}

#[test]
fn foreign_and_broken_files_are_rejected() {
    assert_eq!(
        parse_with(|d| d["format"] = json!("other")).unwrap_err(),
        ProjectError::NotAProject
    );
    assert_eq!(
        parse_with(|d| drop(d.as_object_mut().unwrap().remove("format"))).unwrap_err(),
        ProjectError::NotAProject
    );
    assert_eq!(
        parse_with(|d| d["version"] = json!("1")).unwrap_err(),
        ProjectError::MissingVersion
    );
    assert!(matches!(
        scene_from_json("{ not json"),
        Err(ProjectError::Malformed(_))
    ));
    assert!(matches!(
        scene_from_json(""),
        Err(ProjectError::Malformed(_))
    ));
    assert!(matches!(
        parse_with(|d| drop(d.as_object_mut().unwrap().remove("scene"))),
        Err(ProjectError::Malformed(_))
    ));
    let full = scene_to_json(&sample()).unwrap();
    let truncated = String::from_utf8_lossy(&full.as_bytes()[..200]);
    assert!(scene_from_json(&truncated).is_err());
}

#[test]
fn inconsistent_content_is_rejected() {
    type Edit = Box<dyn FnOnce(&mut Value)>;
    let cases: Vec<Edit> = vec![
        Box::new(|d| d["scene"]["nodes"][1]["id"] = json!(0)), // duplicate id
        Box::new(|d| d["scene"]["nodes"][1]["parent"] = json!(999)), // dangling parent
        Box::new(|d| d["scene"]["nodes"][0]["parent"] = json!(1)), // parent after child
        Box::new(|d| d["scene"]["nodes"][0]["kind"] = json!("dragon")),
        Box::new(|d| d["scene"]["nodes"][0]["rotation"] = json!([0.0, 0.0, 0.0, 0.0])),
        Box::new(|d| d["scene"]["nodes"][0]["translation"] = json!([1.0, 2.0])),
    ];
    for (i, edit) in cases.into_iter().enumerate() {
        let err = parse_with(edit).unwrap_err();
        assert!(
            matches!(err, ProjectError::Invalid(_) | ProjectError::Malformed(_)),
            "case {i}: {err:?}"
        );
    }
}

#[test]
fn non_finite_numbers_cannot_be_saved() {
    let mut scene = Scene::new();
    let mut h = History::default();
    let id = add(&mut scene, &mut h, "bad", None);
    let bad = Transform::from_translation(DVec3::new(f64::NAN, 0.0, 0.0));
    h.execute(&mut scene, SetTransform::new(id, bad)).unwrap();
    assert_eq!(
        scene_to_json(&scene).unwrap_err(),
        ProjectError::NonFinite(id.raw())
    );
}

fn rename_field(d: &mut Value) -> Result<(), String> {
    d["renamed"] = json!(true);
    Ok(())
}

fn failing(_: &mut Value) -> Result<(), String> {
    Err("boom".to_owned())
}

#[test]
fn migrations_run_in_order_and_bump_the_version() {
    let mut d = json!({ "format": PROJECT_FORMAT, "version": 2 });
    let order: &[Migration] = &[
        |d| rename_field(d),
        |d| {
            d["step3"] = json!(d.get("renamed").is_some());
            Ok(())
        },
    ];
    // Versions 2 -> 3 -> 4 : both steps run; starting at 3 only the second does.
    migrate(&mut d, 4, 2, order).unwrap();
    assert_eq!(d["version"], 4);
    assert_eq!(d["step3"], true);

    let mut late = json!({ "format": PROJECT_FORMAT, "version": 3 });
    migrate(&mut late, 4, 2, order).unwrap();
    assert_eq!(late["version"], 4);
    assert_eq!(late["step3"], false);
    assert!(late.get("renamed").is_none());
}

#[test]
fn failing_or_missing_migration_is_an_error() {
    let mut d = json!({ "format": PROJECT_FORMAT, "version": 1 });
    let err = migrate(&mut d, 2, 1, &[failing]).unwrap_err();
    assert_eq!(
        err,
        ProjectError::Migration {
            from: 1,
            reason: "boom".into()
        }
    );
    let err = migrate(&mut d, 2, 1, &[]).unwrap_err();
    assert!(matches!(err, ProjectError::Migration { from: 1, .. }));
}

#[test]
fn the_compositing_graph_round_trips_and_is_absent_when_unset() {
    let mut scene = sample();
    assert!(doc(&scene)["scene"].get("compositing").is_none());
    let graph = json!({"version": 1, "nodes": [{"id": 0, "extra": [1.5, "é"]}]});
    scene.compositing = Some(graph.clone());
    assert_eq!(doc(&scene)["scene"]["compositing"], graph);
    let loaded = scene_from_json(&scene_to_json(&scene).unwrap()).unwrap();
    assert_eq!(loaded.compositing(), Some(&graph));
    assert_eq!(loaded, scene);
}

#[test]
fn a_version_20_file_loads_without_a_graph_and_a_bad_graph_is_rejected() {
    let old = parse_with(|d| d["version"] = json!(20)).unwrap();
    assert_eq!(old.compositing(), None);
    let err = parse_with(|d| d["scene"]["compositing"] = json!("nope")).unwrap_err();
    assert!(matches!(err, ProjectError::Invalid(_)), "{err:?}");
}
