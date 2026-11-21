//! Exporting the viewport's point of view as a glTF camera.

mod common;

use common::{TempDir, add};
use glam::{DQuat, DVec3};
use serde_json::Value;
use space3d_core::{History, NodeId, NodeKind, PrimitiveKind, Scene, Transform};
use space3d_io::{
    ExportCamera, ModelConvention, ModelIoError, UpAxis, export_model_with_camera,
    export_selection_with_camera, import_model_with,
};

fn cube_scene() -> (Scene, NodeId) {
    let mut scene = Scene::new();
    let mut history = History::default();
    let id = add(
        &mut scene,
        &mut history,
        "box",
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform::from_translation(DVec3::new(0.0, 1.0, 0.0)),
    );
    (scene, id)
}

fn view() -> ExportCamera {
    ExportCamera::new(
        DVec3::new(4.0, 3.0, 6.0),
        DVec3::new(-4.0, -2.0, -6.0),
        DVec3::Y,
        0.8,
    )
}

fn near(a: DVec3, b: DVec3) -> bool {
    (a - b).length() < 1e-5
}

fn document(path: &std::path::Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

#[test]
fn the_view_comes_back_as_the_first_camera_in_both_gltf_formats() {
    let dir = TempDir::new("camexp-round");
    let (scene, _) = cube_scene();
    let want = view();
    for file in ["view.glb", "view.gltf"] {
        let path = dir.path(file);
        let summary =
            export_model_with_camera(&path, &scene, &ModelConvention::SCENE, Some(&want)).unwrap();
        assert!(summary.camera, "{file}");
        assert_eq!(summary.meshes, 1, "{file}: the geometry is still written");
        let model = import_model_with(&path, &ModelConvention::SCENE).unwrap();
        let got = model.camera.expect("the camera comes back");
        assert!(near(got.eye, want.eye), "{file}: {:?}", got.eye);
        assert!(
            near(got.forward, want.forward.normalize()),
            "{file}: {:?}",
            got.forward
        );
        assert!((got.yfov.unwrap() - 0.8).abs() < 1e-6, "{file}");
        assert!(model.summary.view_camera, "{file}");
    }
}

#[test]
fn no_camera_is_written_unless_asked_for_and_never_in_an_obj() {
    let dir = TempDir::new("camexp-off");
    let (scene, _) = cube_scene();
    let plain = dir.path("plain.gltf");
    let summary = export_model_with_camera(&plain, &scene, &ModelConvention::SCENE, None).unwrap();
    assert!(!summary.camera);
    let doc = document(&plain);
    assert!(doc.get("cameras").is_none(), "no cameras array");
    assert!(
        doc["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|n| n.get("camera").is_none())
    );
    assert!(
        import_model_with(&plain, &ModelConvention::SCENE)
            .unwrap()
            .camera
            .is_none()
    );

    // An OBJ file has no cameras: the export still succeeds and says nothing was written.
    let obj = dir.path("view.obj");
    let summary =
        export_model_with_camera(&obj, &scene, &ModelConvention::SCENE, Some(&view())).unwrap();
    assert!(!summary.camera);
    assert_eq!(summary.meshes, 1);
}

#[test]
fn the_camera_node_looks_along_minus_z_with_its_up_on_screen() {
    let dir = TempDir::new("camexp-axes");
    let (scene, _) = cube_scene();
    // A rolled view: up leans towards +X, and is not even perpendicular to the direction.
    let rolled = ExportCamera::new(
        DVec3::new(1.0, 2.0, 3.0),
        DVec3::NEG_Z,
        DVec3::new(1.0, 1.0, 0.5),
        1.1,
    );
    let path = dir.path("rolled.gltf");
    export_model_with_camera(&path, &scene, &ModelConvention::SCENE, Some(&rolled)).unwrap();
    let doc = document(&path);
    let node = doc["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n.get("camera").is_some())
        .expect("a camera node");
    let q: Vec<f64> = node["rotation"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    let rotation = DQuat::from_xyzw(q[0], q[1], q[2], q[3]);
    assert!(near(rotation * DVec3::NEG_Z, DVec3::NEG_Z), "looks ahead");
    let up = DVec3::new(1.0, 1.0, 0.5);
    let wanted = (up - up.dot(DVec3::NEG_Z) * DVec3::NEG_Z).normalize();
    assert!(
        near(rotation * DVec3::Y, wanted),
        "up is the given up made perpendicular: {:?}",
        rotation * DVec3::Y
    );
    assert_eq!(doc["cameras"][0]["type"], "perspective");
    assert!((doc["cameras"][0]["perspective"]["yfov"].as_f64().unwrap() - 1.1).abs() < 1e-6);
    assert!(
        doc["scenes"][0]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| *n == doc["nodes"].as_array().unwrap().len() - 1),
        "the camera node is a root of the scene"
    );
}

#[test]
fn the_files_units_and_up_axis_apply_to_the_camera() {
    let dir = TempDir::new("camexp-units");
    let (scene, _) = cube_scene();
    let convention = ModelConvention {
        unit: 0.01,
        up: UpAxis::Z,
    };
    let want = view();
    let path = dir.path("cm.gltf");
    export_model_with_camera(&path, &scene, &convention, Some(&want)).unwrap();
    // Read back with the same convention: the scene's own pose.
    let got = import_model_with(&path, &convention)
        .unwrap()
        .camera
        .unwrap();
    assert!(near(got.eye, want.eye), "{:?}", got.eye);
    assert!(near(got.forward, want.forward.normalize()));
    // Read back as metres, Y up: the raw numbers of the file, in centimetres and Z up.
    let raw = import_model_with(&path, &ModelConvention::SCENE)
        .unwrap()
        .camera
        .unwrap();
    assert!(
        near(raw.eye, DVec3::new(400.0, -600.0, 300.0)),
        "(x, y, z) -> (x, -z, y) in cm: {:?}",
        raw.eye
    );
    // The near plane follows the unit: 10 cm = 10 units.
    let doc = document(&path);
    assert!((doc["cameras"][0]["perspective"]["znear"].as_f64().unwrap() - 10.0).abs() < 1e-4);
}

#[test]
fn a_selection_export_carries_the_camera_too() {
    let dir = TempDir::new("camexp-selection");
    let (scene, id) = cube_scene();
    let path = dir.path("part.glb");
    let summary =
        export_selection_with_camera(&path, &scene, id, &ModelConvention::SCENE, Some(&view()))
            .unwrap();
    assert!(summary.camera);
    assert!(
        import_model_with(&path, &ModelConvention::SCENE)
            .unwrap()
            .camera
            .is_some()
    );
}

#[test]
fn a_view_that_cannot_be_written_is_refused_and_nothing_is_written() {
    let dir = TempDir::new("camexp-bad");
    let (scene, _) = cube_scene();
    let bad = [
        ExportCamera::new(DVec3::new(f64::NAN, 0.0, 0.0), DVec3::NEG_Z, DVec3::Y, 0.8),
        ExportCamera::new(DVec3::ZERO, DVec3::ZERO, DVec3::Y, 0.8),
        ExportCamera::new(DVec3::ZERO, DVec3::Y, DVec3::Y, 0.8),
        ExportCamera::new(DVec3::ZERO, DVec3::NEG_Z, DVec3::Y, 0.0),
        ExportCamera::new(DVec3::ZERO, DVec3::NEG_Z, DVec3::Y, 3.2),
        ExportCamera::new(DVec3::ZERO, DVec3::NEG_Z, DVec3::Y, f64::NAN),
    ];
    for (i, camera) in bad.iter().enumerate() {
        let path = dir.path(&format!("bad{i}.glb"));
        let err = export_model_with_camera(&path, &scene, &ModelConvention::SCENE, Some(camera))
            .unwrap_err();
        assert!(matches!(err, ModelIoError::NotFinite { .. }), "{i}: {err}");
        assert!(!path.exists(), "{i}: nothing written");
    }
}

#[test]
fn a_camera_alone_is_not_something_to_export() {
    let dir = TempDir::new("camexp-empty");
    let path = dir.path("empty.glb");
    let err =
        export_model_with_camera(&path, &Scene::new(), &ModelConvention::SCENE, Some(&view()))
            .unwrap_err();
    assert!(matches!(err, ModelIoError::NothingToExport), "{err}");
    assert!(!path.exists());
}
