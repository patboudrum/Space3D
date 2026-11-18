//! A mirror plane away from the origin: project format 24 and "around another object".

use glam::{DQuat, DVec3};
use serde_json::{Value, json};
use space3d_core::{
    AddNode, Axis, History, MirrorParams, Modifier, ModifierKind, NodeId, NodeKind, PrimitiveKind,
    ProjectError, Scene, SetModifiers, SetTransform, Transform, scene_from_json, scene_to_json,
};

fn mirror_at(offset: f64) -> Modifier {
    Modifier::new(ModifierKind::Mirror(MirrorParams {
        axis: Axis::Y,
        offset,
        ..MirrorParams::default()
    }))
}

fn cube_scene() -> (Scene, History, NodeId) {
    let mut scene = Scene::new();
    let mut history = History::default();
    let id = scene.allocate_id();
    history
        .execute(
            &mut scene,
            AddNode::new(id, "Obj", NodeKind::Mesh(PrimitiveKind::Cube)),
        )
        .unwrap();
    (scene, history, id)
}

#[test]
fn the_offset_is_stored_only_when_it_is_not_zero_and_round_trips() {
    let (mut scene, mut history, id) = cube_scene();
    history
        .execute(&mut scene, SetModifiers::new(id, vec![mirror_at(-3.5)]))
        .unwrap();
    let text = scene_to_json(&scene).unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["version"], space3d_core::PROJECT_VERSION);
    assert_eq!(doc["scene"]["nodes"][0]["modifiers"][0]["offset"], -3.5);
    let loaded = scene_from_json(&text).unwrap();
    assert_eq!(
        loaded.node(id).unwrap().modifiers,
        scene.node(id).unwrap().modifiers
    );
    assert_eq!(scene_to_json(&loaded).unwrap(), text);
}

#[test]
fn a_version_23_mirror_has_no_offset_and_none_is_written_for_zero() {
    let doc = json!({
        "format": "space3d-project", "version": 23,
        "scene": {"nodes": [{
            "id": 1, "name": "Obj", "kind": {"mesh": "cube"},
            "modifiers": [{"type": "mirror", "axis": "x", "merge": false, "merge_distance": 0.001}]
        }]}
    });
    // Whatever else a minimal document needs, the stored modifier must read back with offset 0.
    let (mut scene, mut history, id) = cube_scene();
    history
        .execute(&mut scene, SetModifiers::new(id, vec![mirror_at(-3.5)]))
        .unwrap();
    let mut saved: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    let stored = &mut saved["scene"]["nodes"][0]["modifiers"][0];
    *stored = doc["scene"]["nodes"][0]["modifiers"][0].clone();
    saved["version"] = json!(23);
    let loaded = scene_from_json(&saved.to_string()).unwrap();
    let ModifierKind::Mirror(p) = loaded.node(id).unwrap().modifiers[0].kind else {
        panic!("a mirror")
    };
    assert_eq!(p.offset, 0.0);

    let again: Value = serde_json::from_str(&scene_to_json(&loaded).unwrap()).unwrap();
    assert!(
        again["scene"]["nodes"][0]["modifiers"][0]
            .get("offset")
            .is_none()
    );
}

#[test]
fn a_bad_offset_is_refused() {
    let (mut scene, mut history, id) = cube_scene();
    for offset in [f64::NAN, f64::INFINITY] {
        assert!(
            history
                .execute(&mut scene, SetModifiers::new(id, vec![mirror_at(offset)]))
                .is_err()
        );
    }
    history
        .execute(&mut scene, SetModifiers::new(id, vec![mirror_at(-3.5)]))
        .unwrap();
    let good: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    let mut doc = good.clone();
    doc["scene"]["nodes"][0]["modifiers"][0]["offset"] = json!("far");
    assert!(matches!(
        scene_from_json(&doc.to_string()),
        Err(ProjectError::Malformed(_))
    ));
}

fn place(
    scene: &mut Scene,
    history: &mut History,
    name: &str,
    t: Transform,
) -> space3d_core::NodeId {
    let id = scene.allocate_id();
    history
        .execute(scene, AddNode::new(id, name, NodeKind::Group))
        .unwrap();
    history.execute(scene, SetTransform::new(id, t)).unwrap();
    id
}

#[test]
fn another_objects_origin_is_seen_in_the_local_space_of_the_first() {
    let (mut scene, mut history, _) = cube_scene();
    let turned = Transform {
        translation: DVec3::new(10.0, 0.0, 0.0),
        rotation: DQuat::from_rotation_z(std::f64::consts::FRAC_PI_2),
        scale: DVec3::splat(2.0),
    };
    let a = place(&mut scene, &mut history, "A", turned);
    let b = place(
        &mut scene,
        &mut history,
        "B",
        Transform {
            translation: DVec3::new(10.0, 4.0, 0.0),
            ..Transform::IDENTITY
        },
    );
    // World (10, 4, 0) = A's origin + R(90 deg about Z) * (2 * (2, 0, 0)).
    let local = scene.origin_in_local_space(a, b).unwrap();
    assert!(
        (local - DVec3::new(2.0, 0.0, 0.0)).length() < 1e-12,
        "{local}"
    );
    assert_eq!(scene.origin_in_local_space(a, a), Some(DVec3::ZERO));
    // Seen from B (unit scale, no turn) A's origin is (0, -4, 0) away.
    let back = scene.origin_in_local_space(b, a).unwrap();
    assert!(
        (back - DVec3::new(0.0, -4.0, 0.0)).length() < 1e-12,
        "{back}"
    );
}

#[test]
fn a_child_and_unknown_or_flat_nodes_are_handled() {
    let (mut scene, mut history, _) = cube_scene();
    let a = place(
        &mut scene,
        &mut history,
        "A",
        Transform {
            translation: DVec3::new(1.0, 2.0, 3.0),
            ..Transform::IDENTITY
        },
    );
    let unknown = scene.allocate_id(); // reserved, never added
    assert_eq!(scene.origin_in_local_space(a, unknown), None);
    assert_eq!(scene.origin_in_local_space(unknown, a), None);
    let flat = place(
        &mut scene,
        &mut history,
        "Flat",
        Transform {
            scale: DVec3::new(1.0, 0.0, 1.0),
            ..Transform::IDENTITY
        },
    );
    assert_eq!(scene.origin_in_local_space(flat, a), None, "not invertible");
}
