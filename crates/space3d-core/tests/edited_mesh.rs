//! Edited meshes: undo-able `SetMesh`, picking against the edited geometry, project format v2.

use glam::DVec3;
use serde_json::{Value, json};
use space3d_core::{
    AddNode, History, NodeId, NodeKind, PROJECT_VERSION, PrimitiveKind, Ray, Scene, SceneError,
    SelectionError, SetMesh, SharedMesh, pick, scene_from_json, scene_to_json,
};
use space3d_mesh::{RegionMode, extrude_faces};

fn scene_with_cube() -> (Scene, History, NodeId) {
    let mut scene = Scene::new();
    let mut history = History::default();
    let id = scene.allocate_id();
    history
        .execute(
            &mut scene,
            AddNode::new(id, "Cube", NodeKind::Mesh(PrimitiveKind::Cube)),
        )
        .unwrap();
    (scene, history, id)
}

/// The cube with its top face (+Y) extruded by `distance`.
fn extruded(distance: f64) -> SharedMesh {
    let cube = PrimitiveKind::Cube.mesh();
    let top = cube
        .faces()
        .find(|&f| cube.face_normal(f).dot(DVec3::Y) > 0.99)
        .unwrap();
    let result = extrude_faces(cube, &[top], distance, RegionMode::Region).unwrap();
    SharedMesh::new(result.mesh)
}

fn down_ray() -> Ray {
    Ray {
        origin: DVec3::new(0.0, 10.0, 0.0),
        dir: DVec3::NEG_Y,
    }
}

#[test]
fn set_mesh_is_undoable_and_restores_the_identity() {
    let (mut scene, mut history, id) = scene_with_cube();
    let original = scene.node(id).unwrap().shared_mesh().unwrap().clone();
    assert_eq!(original.id(), 1, "primitives have fixed ids");

    let edited = extruded(1.0);
    assert!(edited.id() >= 1_000, "edited meshes get fresh ids");
    history
        .execute(&mut scene, SetMesh::new(id, edited.clone()))
        .unwrap();
    let node = scene.node(id).unwrap();
    assert_eq!(node.shared_mesh().unwrap(), &edited);
    assert_eq!(node.mesh().unwrap().face_count(), 10);

    history.undo(&mut scene).unwrap();
    assert_eq!(scene.node(id).unwrap().shared_mesh().unwrap(), &original);
    assert!(scene.node(id).unwrap().edited.is_none());
    history.redo(&mut scene).unwrap();
    assert_eq!(scene.node(id).unwrap().shared_mesh().unwrap(), &edited);
}

#[test]
fn set_mesh_rejects_groups_and_missing_nodes() {
    let (mut scene, mut history, _) = scene_with_cube();
    let group = scene.allocate_id();
    history
        .execute(&mut scene, AddNode::new(group, "G", NodeKind::Group))
        .unwrap();
    let err = history
        .execute(&mut scene, SetMesh::new(group, extruded(1.0)))
        .unwrap_err();
    assert_eq!(err, SceneError::NotAMesh(group));
    let ghost = scene.allocate_id();
    let err = history
        .execute(&mut scene, SetMesh::new(ghost, extruded(1.0)))
        .unwrap_err();
    assert!(matches!(err, SceneError::NotFound(_)));
}

#[test]
fn picking_sees_the_edited_geometry() {
    let (mut scene, mut history, id) = scene_with_cube();
    let before = pick(&scene, down_ray()).unwrap();
    assert!((before.t - 9.0).abs() < 1e-9, "top of the cube is at y = 1");
    history
        .execute(&mut scene, SetMesh::new(id, extruded(1.0)))
        .unwrap();
    let after = pick(&scene, down_ray()).unwrap();
    assert!((after.t - 8.0).abs() < 1e-9, "extruded top is at y = 2");
}

#[test]
fn edited_meshes_round_trip_exactly_through_the_project_file() {
    let (mut scene, mut history, id) = scene_with_cube();
    history
        .execute(&mut scene, SetMesh::new(id, extruded(0.3)))
        .unwrap();
    let text = scene_to_json(&scene).unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["version"], PROJECT_VERSION);
    assert_eq!(doc["scene"]["nodes"][0]["kind"], "cube");

    let loaded = scene_from_json(&text).unwrap();
    let (a, b) = (scene.node(id).unwrap(), loaded.node(id).unwrap());
    assert_eq!(
        a.mesh().unwrap(),
        b.mesh().unwrap(),
        "same topology and positions"
    );
    assert_eq!(scene_to_json(&loaded).unwrap(), text);
}

#[test]
fn untouched_primitives_do_not_store_a_mesh() {
    let (scene, _, _) = scene_with_cube();
    let doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    assert!(doc["scene"]["nodes"][0].get("mesh").is_none());
}

#[test]
fn version_1_files_still_load() {
    let (scene, _, id) = scene_with_cube();
    let mut doc: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    doc["version"] = json!(1);
    let loaded = scene_from_json(&doc.to_string()).unwrap();
    assert_eq!(
        loaded.node(id).unwrap().kind,
        NodeKind::Mesh(PrimitiveKind::Cube)
    );
}

#[test]
fn invalid_stored_meshes_are_rejected() {
    let (mut scene, mut history, id) = scene_with_cube();
    history
        .execute(&mut scene, SetMesh::new(id, extruded(0.3)))
        .unwrap();
    let good: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    let broken = |edit: &dyn Fn(&mut Value)| {
        let mut doc = good.clone();
        edit(&mut doc["scene"]["nodes"][0]["mesh"]);
        scene_from_json(&doc.to_string()).unwrap_err().to_string()
    };
    assert!(broken(&|m| m["faces"][0] = json!([0, 1])).contains("invalid mesh"));
    assert!(broken(&|m| m["faces"][0][0] = json!(500)).contains("invalid mesh"));
    assert!(broken(&|m| m["faces"] = json!([])).contains("invalid mesh"));

    let mut group = good.clone();
    group["scene"]["nodes"][0]["kind"] = json!("group");
    let err = scene_from_json(&group.to_string()).unwrap_err().to_string();
    assert!(err.contains("not a mesh node"), "{err}");
}

#[test]
fn edit_face_runs_each_operator_on_the_selected_face() {
    use space3d_core::{MeshOp, edit_face};
    let (mut scene, mut history, id) = scene_with_cube();
    let top = PrimitiveKind::Cube
        .mesh()
        .faces()
        .find(|&f| PrimitiveKind::Cube.mesh().face_normal(f).dot(DVec3::Y) > 0.99)
        .unwrap()
        .index() as u32;

    let faces = [
        (MeshOp::Extrude, 10),
        (MeshOp::Inset, 10),
        (MeshOp::Bevel, 10),
    ];
    for (op, expected) in faces {
        let edit = edit_face(&scene, id, top, op, 0.2).unwrap();
        assert_eq!(edit.faces, [top], "{op:?}");
        assert!(edit.mesh.is_closed(), "{op:?}");
        edit.mesh.validate().unwrap();
        assert!(edit.mesh.face_count() >= expected, "{op:?}");
        assert!(scene.node(id).unwrap().edited.is_none(), "scene untouched");
    }
    // Chained edits through the history, then fully undone.
    for (op, amount) in [
        (MeshOp::Inset, 0.2),
        (MeshOp::Extrude, 0.2),
        (MeshOp::Bevel, 0.05),
    ] {
        let edit = edit_face(&scene, id, top, op, amount).unwrap();
        history
            .execute(&mut scene, SetMesh::new(id, edit.mesh))
            .unwrap();
    }
    while history.undo_len() > 1 {
        history.undo(&mut scene).unwrap();
    }
    assert!(scene.node(id).unwrap().edited.is_none());
}

#[test]
fn edit_face_reports_bad_requests_as_errors() {
    use space3d_core::{MeshOp, edit_face};
    let (mut scene, _, id) = scene_with_cube();
    let group = scene.allocate_id();
    History::default()
        .execute(&mut scene, AddNode::new(group, "G", NodeKind::Group))
        .unwrap();
    assert!(matches!(
        edit_face(&scene, id, 99, MeshOp::Extrude, 1.0),
        Err(SceneError::Selection(SelectionError::FaceMissing))
    ));
    assert!(matches!(
        edit_face(&scene, id, 0, MeshOp::Inset, 5.0),
        Err(SceneError::Mesh(_))
    ));
    assert!(matches!(
        edit_face(&scene, id, 0, MeshOp::Bevel, 0.0),
        Err(SceneError::Mesh(_))
    ));
    assert_eq!(
        edit_face(&scene, group, 0, MeshOp::Extrude, 1.0),
        Err(SceneError::NotAMesh(group))
    );
}

#[test]
fn transform_face_moves_only_that_faces_vertices() {
    use glam::DMat4;
    use space3d_core::transform_face;
    let (mut scene, mut history, id) = scene_with_cube();
    let cube = PrimitiveKind::Cube.mesh();
    let top = cube
        .faces()
        .find(|&f| cube.face_normal(f).dot(DVec3::Y) > 0.99)
        .unwrap();
    let moved = transform_face(
        &scene,
        id,
        top.index() as u32,
        DMat4::from_translation(DVec3::new(0.0, 1.0, 0.0)),
    )
    .unwrap();
    assert!(
        scene.node(id).unwrap().edited.is_none(),
        "preview leaves the scene alone"
    );
    moved.validate().unwrap();
    assert_eq!(moved.face_count(), cube.face_count(), "same topology");
    let top_vertices = cube.face_vertices(top);
    for v in cube.vertices() {
        let (was, now) = (cube.position(v), moved.position(v));
        if top_vertices.contains(&v) {
            assert_eq!(now, was + DVec3::Y);
        } else {
            assert_eq!(now, was);
        }
    }
    // Raising a face of a cube by its own height doubles the part above the middle: volume 8 + 4.
    assert!((moved.signed_volume() - 12.0).abs() < 1e-9);

    history
        .execute(&mut scene, SetMesh::new(id, moved))
        .unwrap();
    let again = transform_face(&scene, id, top.index() as u32, DMat4::IDENTITY).unwrap();
    assert_eq!(
        again.positions(),
        scene.node(id).unwrap().mesh().unwrap().positions()
    );

    let nan = DMat4::from_translation(DVec3::splat(f64::NAN));
    assert!(matches!(
        transform_face(&scene, id, 0, nan),
        Err(SceneError::Mesh(_))
    ));
    assert!(matches!(
        transform_face(&scene, id, 999, DMat4::IDENTITY),
        Err(SceneError::Selection(SelectionError::FaceMissing))
    ));
}

/// Face of the cube looking along `dir`.
fn cube_face(dir: DVec3) -> u32 {
    let cube = PrimitiveKind::Cube.mesh();
    cube.faces()
        .find(|&f| cube.face_normal(f).dot(dir) > 0.99)
        .unwrap()
        .index() as u32
}

#[test]
fn edit_faces_works_on_a_selection_in_region_or_individual_mode() {
    use space3d_core::{MeshOp, edit_faces};
    let (scene, _, id) = scene_with_cube();
    let (top, front) = (cube_face(DVec3::Y), cube_face(DVec3::Z));
    let run = |op, mode| edit_faces(&scene, id, &[top, front], op, 0.3, mode).unwrap();

    // Region: one bent region, 6 walls along its outline. Individual: 4 walls per face.
    let region = run(MeshOp::Extrude, RegionMode::Region);
    let each = run(MeshOp::Extrude, RegionMode::Individual);
    assert_eq!(region.mesh.face_count(), 6 + 6);
    assert_eq!(each.mesh.face_count(), 6 + 8);
    assert_eq!(region.faces, [top, front], "the moved faces stay selected");
    for edit in [&region, &each] {
        edit.mesh.validate().unwrap();
        assert!(edit.mesh.is_closed());
    }
    assert_ne!(region.mesh, each.mesh);

    // Inset: the inner faces stay selected in both modes.
    let inset = run(MeshOp::Inset, RegionMode::Individual);
    assert_eq!(inset.faces, [top, front]);
    inset.mesh.validate().unwrap();

    // Bevel: along the outline of the selection only; the selection is kept.
    let bevel = run(MeshOp::Bevel, RegionMode::Region);
    assert_eq!(bevel.faces, [top, front]);
    bevel.mesh.validate().unwrap();
    assert!(bevel.mesh.signed_volume() < 8.0);
    assert!(scene.node(id).unwrap().edited.is_none(), "scene untouched");
}

#[test]
fn edit_faces_refuses_empty_unknown_and_unsupported_selections() {
    use space3d_core::{MeshOp, edit_faces};
    let (scene, _, id) = scene_with_cube();
    let top = cube_face(DVec3::Y);
    for (faces, expected) in [
        (vec![], SelectionError::NoFace),
        (vec![top, 99], SelectionError::FaceMissing),
    ] {
        for op in [MeshOp::Extrude, MeshOp::Inset, MeshOp::Bevel] {
            let r = edit_faces(&scene, id, &faces, op, 0.2, RegionMode::Region);
            assert_eq!(
                r.err(),
                Some(SceneError::Selection(expected)),
                "{faces:?} {op:?}"
            );
        }
    }
    // A face listed twice counts once.
    for op in [MeshOp::Extrude, MeshOp::Inset, MeshOp::Bevel] {
        let once = edit_faces(&scene, id, &[top], op, 0.2, RegionMode::Region).unwrap();
        let twice = edit_faces(&scene, id, &[top, top], op, 0.2, RegionMode::Region).unwrap();
        assert_eq!(once.faces, twice.faces, "{op:?}");
        assert!(*once.mesh == *twice.mesh, "{op:?}");
    }
    // Every face: no outline to bevel.
    let all: Vec<u32> = (0..6).collect();
    assert!(edit_faces(&scene, id, &all, MeshOp::Bevel, 0.1, RegionMode::Region).is_err());
}

#[test]
fn transform_faces_moves_the_shared_vertices_once() {
    use glam::DMat4;
    use space3d_core::{faces_centroid, transform_faces};
    let (scene, _, id) = scene_with_cube();
    let cube = PrimitiveKind::Cube.mesh();
    let (top, front) = (cube_face(DVec3::Y), cube_face(DVec3::Z));
    let up = DMat4::from_translation(DVec3::Y);
    let moved = transform_faces(&scene, id, &[top, front], up).unwrap();
    moved.validate().unwrap();
    let in_selection = |v| {
        [top, front].iter().any(|&f| {
            cube.face_vertices(space3d_mesh::FaceId::from_index(f as usize))
                .contains(&v)
        })
    };
    for v in cube.vertices() {
        let expected = cube.position(v)
            + if in_selection(v) {
                DVec3::Y
            } else {
                DVec3::ZERO
            };
        assert_eq!(moved.position(v), expected, "a shared vertex moves once");
    }
    // Listing a face twice changes nothing; so does the order.
    let twice = transform_faces(&scene, id, &[front, top, front], up).unwrap();
    assert_eq!(twice.positions(), moved.positions());
    assert!(transform_faces(&scene, id, &[], up).is_err());
    assert!(transform_faces(&scene, id, &[top, 99], up).is_err());

    // The pivot is the average of the distinct vertices: the middle of the cube for two opposite
    // faces, and the middle of one face alone.
    let c = faces_centroid(&scene, id, &[top, cube_face(DVec3::NEG_Y)]).unwrap();
    assert!(c.length() < 1e-12, "{c:?}");
    let c = faces_centroid(&scene, id, &[top]).unwrap();
    assert!((c - DVec3::Y).length() < 1e-12);
    assert!(faces_centroid(&scene, id, &[]).is_none());
    assert!(faces_centroid(&scene, id, &[99]).is_none());
}
