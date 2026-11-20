//! Modifier stacks on scene nodes: undo-able `SetModifiers`, picking, editing the base mesh under
//! a stack, project format v3.

use glam::DVec3;
use serde_json::{Value, json};
use space3d_core::{
    AddNode, ArrayParams, Axis, History, MeshOp, MirrorParams, Modifier, ModifierKind, NodeId,
    NodeKind, PrimitiveKind, ProjectError, Ray, Scene, SceneError, SetMesh, SetModifiers,
    SharedMesh, edit_face, pick, scene_from_json, scene_to_json,
};

fn scene_with(kind: NodeKind) -> (Scene, History, NodeId) {
    let mut scene = Scene::new();
    let mut history = History::default();
    let id = scene.allocate_id();
    history
        .execute(&mut scene, AddNode::new(id, "Obj", kind))
        .unwrap();
    (scene, history, id)
}

fn cube() -> (Scene, History, NodeId) {
    scene_with(NodeKind::Mesh(PrimitiveKind::Cube))
}

fn array3() -> Modifier {
    Modifier::new(ModifierKind::Array(ArrayParams {
        count: 3,
        relative: DVec3::X,
        constant: DVec3::ZERO,
        ..ArrayParams::default()
    }))
}

fn mirror(axis: Axis) -> Modifier {
    Modifier::new(ModifierKind::Mirror(MirrorParams {
        axis,
        ..MirrorParams::default()
    }))
}

fn ray_down_at(x: f64) -> Ray {
    Ray {
        origin: DVec3::new(x, 10.0, 0.0),
        dir: DVec3::NEG_Y,
    }
}

#[test]
fn set_modifiers_changes_what_is_shown_and_undo_restores_the_identity() {
    let (mut scene, mut history, id) = cube();
    let original = scene.node(id).unwrap().shared_mesh().unwrap().clone();

    history
        .execute(&mut scene, SetModifiers::new(id, vec![array3()]))
        .unwrap();
    let node = scene.node(id).unwrap();
    assert_eq!(node.mesh().unwrap().face_count(), 18);
    assert_eq!(node.base_mesh().unwrap().face_count(), 6, "base untouched");
    let shown = node.shared_mesh().unwrap().clone();
    assert_ne!(shown, original);

    history.undo(&mut scene).unwrap();
    let node = scene.node(id).unwrap();
    assert_eq!(node.shared_mesh().unwrap(), &original);
    assert!(node.modifiers.is_empty() && node.evaluated.is_none());

    history.redo(&mut scene).unwrap();
    assert_eq!(scene.node(id).unwrap().mesh().unwrap().face_count(), 18);
    // Clearing the stack shows the base mesh again.
    history
        .execute(&mut scene, SetModifiers::new(id, vec![]))
        .unwrap();
    assert_eq!(scene.node(id).unwrap().shared_mesh().unwrap(), &original);
}

#[test]
fn a_stack_that_cannot_apply_is_refused_without_a_trace() {
    let (mut scene, mut history, id) = cube();
    let before = scene.clone();
    let steps = history.undo_len();
    let bad = Modifier::new(ModifierKind::Array(ArrayParams {
        count: 0,
        ..ArrayParams::default()
    }));
    let err = history
        .execute(&mut scene, SetModifiers::new(id, vec![array3(), bad]))
        .unwrap_err();
    assert!(
        matches!(err, SceneError::Modifier { index: 1, .. }),
        "{err:?}"
    );
    assert!(err.to_string().starts_with("modifier 2:"), "{err}");
    assert_eq!(scene, before);
    assert_eq!(history.undo_len(), steps);

    let (mut group_scene, mut group_history, group) = scene_with(NodeKind::Group);
    let err = group_history
        .execute(&mut group_scene, SetModifiers::new(group, vec![array3()]))
        .unwrap_err();
    assert_eq!(err, SceneError::NotAMesh(group));
}

#[test]
fn picking_hits_the_copies_and_reports_the_base_face() {
    let (mut scene, mut history, id) = cube();
    assert!(pick(&scene, ray_down_at(4.0)).is_none());
    history
        .execute(&mut scene, SetModifiers::new(id, vec![array3()]))
        .unwrap();
    // Copies are at x = 0, 2 and 4.
    let node = scene.node(id).unwrap();
    for x in [0.0, 2.0, 4.0] {
        let hit = pick(&scene, ray_down_at(x)).unwrap_or_else(|| panic!("nothing at x = {x}"));
        let base_face = hit.face.unwrap().index() as u32;
        assert!(
            base_face < 6,
            "a base face index, not a copy's: {base_face}"
        );
        let normal = node
            .base_mesh()
            .unwrap()
            .face_normal(space3d_core_face(base_face));
        assert!(normal.y > 0.99, "the top face of the base cube");
    }
    // The original instance is what `display_face` highlights.
    let top = pick(&scene, ray_down_at(4.0))
        .unwrap()
        .face
        .unwrap()
        .index() as u32;
    let shown = node.display_face(top).unwrap();
    assert_eq!(node.base_face(shown), Some(top));
    assert!(shown < 6, "the original, not the last copy");
}

fn space3d_core_face(index: u32) -> space3d_mesh::FaceId {
    space3d_mesh::FaceId::from_index(index as usize)
}

#[test]
fn editing_the_base_mesh_updates_the_modifiers_and_undo_restores_both() {
    let (mut scene, mut history, id) = cube();
    history
        .execute(&mut scene, SetModifiers::new(id, vec![array3()]))
        .unwrap();
    let before = scene.node(id).unwrap().shared_mesh().unwrap().clone();

    let top = pick(&scene, ray_down_at(0.0))
        .unwrap()
        .face
        .unwrap()
        .index() as u32;
    let edit = edit_face(&scene, id, top, MeshOp::Extrude, 1.0).unwrap();
    history
        .execute(&mut scene, SetMesh::new(id, edit.mesh))
        .unwrap();
    let node = scene.node(id).unwrap();
    assert_eq!(node.base_mesh().unwrap().face_count(), 10);
    assert_eq!(
        node.mesh().unwrap().face_count(),
        30,
        "three extruded copies"
    );
    // The tower is 1 higher on every copy.
    for x in [0.0, 2.0, 4.0] {
        assert!((pick(&scene, ray_down_at(x)).unwrap().t - 8.0).abs() < 1e-9);
    }

    history.undo(&mut scene).unwrap();
    assert_eq!(scene.node(id).unwrap().shared_mesh().unwrap(), &before);
    assert!(node_has_no_edit(&scene, id));
}

fn node_has_no_edit(scene: &Scene, id: NodeId) -> bool {
    scene.node(id).unwrap().edited.is_none()
}

#[test]
fn operators_and_face_centres_use_the_base_mesh() {
    let (mut scene, mut history, id) = cube();
    history
        .execute(
            &mut scene,
            SetModifiers::new(id, vec![mirror(Axis::Y), array3()]),
        )
        .unwrap();
    let node = scene.node(id).unwrap();
    assert!(node.mesh().unwrap().face_count() > 6);
    let centre = node.face_centroid(2).unwrap();
    assert_eq!(
        centre,
        node.base_mesh()
            .unwrap()
            .face_centroid(space3d_core_face(2))
    );
    assert!(
        node.face_centroid(6).is_none(),
        "only the base faces exist for the editor"
    );
    assert!(edit_face(&scene, id, 6, MeshOp::Extrude, 1.0).is_err());
}

#[test]
fn modifiers_round_trip_exactly_through_the_project_file() {
    let (mut scene, mut history, id) = cube();
    let off = Modifier {
        enabled: false,
        ..mirror(Axis::Z)
    };
    history
        .execute(
            &mut scene,
            SetModifiers::new(id, vec![mirror(Axis::Y), array3(), off]),
        )
        .unwrap();
    let text = scene_to_json(&scene).unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["version"], space3d_core::PROJECT_VERSION);
    let stored = &doc["scene"]["nodes"][0]["modifiers"];
    assert_eq!(stored[0]["type"], "mirror");
    assert_eq!(stored[0]["axis"], "y");
    assert_eq!(stored[1]["count"], 3);
    assert_eq!(stored[2]["enabled"], false);

    let loaded = scene_from_json(&text).unwrap();
    let (a, b) = (scene.node(id).unwrap(), loaded.node(id).unwrap());
    assert_eq!(a.modifiers, b.modifiers);
    assert_eq!(
        a.mesh().unwrap().to_polygons(),
        b.mesh().unwrap().to_polygons()
    );
    assert_eq!(scene_to_json(&loaded).unwrap(), text);
}

#[test]
fn nodes_without_modifiers_write_nothing_and_v2_files_still_load() {
    let (scene, _, id) = cube();
    let mut doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    assert!(doc["scene"]["nodes"][0].get("modifiers").is_none());
    doc["version"] = json!(2);
    let loaded = scene_from_json(&doc.to_string()).unwrap();
    assert!(loaded.node(id).unwrap().modifiers.is_empty());
}

#[test]
fn bad_modifier_data_is_refused_when_loading() {
    let (mut scene, mut history, id) = cube();
    history
        .execute(&mut scene, SetModifiers::new(id, vec![mirror(Axis::X)]))
        .unwrap();
    let good: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    let load = |edit: &dyn Fn(&mut Value)| {
        let mut doc = good.clone();
        edit(&mut doc["scene"]["nodes"][0]["modifiers"][0]);
        scene_from_json(&doc.to_string())
    };
    assert!(load(&|_| {}).is_ok());
    assert!(matches!(
        load(&|m| m["axis"] = json!("w")),
        Err(ProjectError::Invalid(_))
    ));
    assert!(matches!(
        load(&|m| m["merge_distance"] = json!(-1.0)),
        Err(ProjectError::Invalid(_))
    ));
    assert!(matches!(
        load(&|m| *m =
            json!({"type": "array", "count": 0, "relative": [1,0,0], "constant": [0,0,0]})),
        Err(ProjectError::Invalid(_))
    ));
    assert!(matches!(
        load(&|m| *m = json!({"type": "twist"})),
        Err(ProjectError::Malformed(_))
    ));

    // Modifiers on a group are refused too.
    let (group_scene, _, _) = scene_with(NodeKind::Group);
    let mut doc: Value = serde_json::from_str(&scene_to_json(&group_scene).unwrap()).unwrap();
    doc["scene"]["nodes"][0]["modifiers"] =
        json!([{"type": "mirror", "axis": "x", "merge": true, "merge_distance": 0.001}]);
    assert!(matches!(
        scene_from_json(&doc.to_string()),
        Err(ProjectError::Invalid(_))
    ));
}

#[test]
fn a_modifier_that_stops_applying_is_skipped_after_a_base_edit() {
    // Mirror (with welding) on a half cube works; moving the mesh onto the plane's other side
    // through SetMesh must not fail the edit: the modifier is simply skipped and reported.
    let (mut scene, mut history, id) = cube();
    let half = {
        let cube = PrimitiveKind::Cube.mesh();
        let all: Vec<_> = cube.vertices().collect();
        SharedMesh::new(cube.with_moved_vertices(&all, |p| p + DVec3::X).unwrap())
    };
    history.execute(&mut scene, SetMesh::new(id, half)).unwrap();
    history
        .execute(&mut scene, SetModifiers::new(id, vec![mirror(Axis::X)]))
        .unwrap();
    assert!(
        scene
            .node(id)
            .unwrap()
            .evaluated
            .as_ref()
            .unwrap()
            .skipped
            .is_empty()
    );

    // Pinch the seam: a plane primitive straddling x = 0 cannot be welded.
    let plane = PrimitiveKind::Plane.mesh().clone();
    history
        .execute(&mut scene, SetMesh::new(id, SharedMesh::new(plane.clone())))
        .unwrap();
    let node = scene.node(id).unwrap();
    assert_eq!(node.evaluated.as_ref().unwrap().skipped, vec![0]);
    assert_eq!(node.mesh().unwrap(), &plane, "shows the unmodified mesh");
}

fn ring() -> Modifier {
    Modifier::new(ModifierKind::Array(ArrayParams {
        count: 6,
        relative: DVec3::ZERO,
        rotation_axis: Axis::Y,
        angle: 60.0,
        pivot: DVec3::new(1.0, 0.0, -2.5),
        ..ArrayParams::default()
    }))
}

#[test]
fn array_rotation_round_trips_and_is_absent_when_unused() {
    let (mut scene, mut history, id) = cube();
    history
        .execute(&mut scene, SetModifiers::new(id, vec![ring(), array3()]))
        .unwrap();
    let text = scene_to_json(&scene).unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    let stored = &doc["scene"]["nodes"][0]["modifiers"];
    assert_eq!(stored[0]["rotation_axis"], "y");
    assert_eq!(stored[0]["angle"], 60.0);
    assert_eq!(stored[0]["pivot"], json!([1.0, 0.0, -2.5]));
    for key in ["rotation_axis", "angle", "pivot"] {
        assert!(
            stored[1].get(key).is_none(),
            "a plain array writes no {key}"
        );
    }
    let loaded = scene_from_json(&text).unwrap();
    assert_eq!(loaded.node(id).unwrap().modifiers, vec![ring(), array3()]);
    assert_eq!(scene_to_json(&loaded).unwrap(), text);
}

#[test]
fn a_version_21_array_loads_without_rotation_and_a_bad_one_is_refused() {
    let (mut scene, mut history, id) = cube();
    history
        .execute(&mut scene, SetModifiers::new(id, vec![array3()]))
        .unwrap();
    let mut doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    doc["version"] = json!(21);
    let loaded = scene_from_json(&doc.to_string()).unwrap();
    assert_eq!(loaded.node(id).unwrap().modifiers, vec![array3()]);

    for (key, value) in [
        ("rotation_axis", json!("w")),
        ("angle", json!(400.0)),
        ("pivot", json!("nope")),
    ] {
        let mut bad = doc.clone();
        bad["scene"]["nodes"][0]["modifiers"][0][key] = value;
        assert!(
            scene_from_json(&bad.to_string()).is_err(),
            "{key} is checked"
        );
    }
}

fn bar() -> Modifier {
    Modifier::new(ModifierKind::Array(ArrayParams {
        count: 3,
        relative: DVec3::X,
        merge: true,
        merge_distance: 0.01,
        ..ArrayParams::default()
    }))
}

#[test]
fn merged_copies_show_as_one_solid_and_round_trip_in_the_project() {
    let (mut scene, mut history, id) = cube();
    history
        .execute(&mut scene, SetModifiers::new(id, vec![bar(), array3()]))
        .unwrap();
    // The cube has edge 1: three copies touching end to end, merged, then three plain copies.
    let node = scene.node(id).unwrap();
    assert!(node.evaluated.as_ref().unwrap().skipped.is_empty());
    assert_eq!(node.mesh().unwrap().face_count(), 3 * 14);

    let text = scene_to_json(&scene).unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    let stored = &doc["scene"]["nodes"][0]["modifiers"];
    assert_eq!(stored[0]["merge"], true);
    assert_eq!(stored[0]["merge_distance"], 0.01);
    for key in ["merge", "merge_distance"] {
        assert!(
            stored[1].get(key).is_none(),
            "a plain array writes no {key}"
        );
    }
    let loaded = scene_from_json(&text).unwrap();
    assert_eq!(loaded.node(id).unwrap().modifiers, vec![bar(), array3()]);
    assert_eq!(scene_to_json(&loaded).unwrap(), text);
}

#[test]
fn a_version_22_array_loads_unmerged_and_a_bad_distance_is_refused() {
    let (mut scene, mut history, id) = cube();
    history
        .execute(&mut scene, SetModifiers::new(id, vec![array3()]))
        .unwrap();
    let mut doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    doc["version"] = json!(22);
    let loaded = scene_from_json(&doc.to_string()).unwrap();
    assert_eq!(loaded.node(id).unwrap().modifiers, vec![array3()]);

    for (key, value) in [("merge_distance", json!(-1.0)), ("merge", json!("yes"))] {
        let mut bad = doc.clone();
        bad["scene"]["nodes"][0]["modifiers"][0][key] = value;
        assert!(
            scene_from_json(&bad.to_string()).is_err(),
            "{key} is checked"
        );
    }
}
