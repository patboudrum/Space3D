//! glTF cameras: the first perspective one gives the view its point of view.

mod common;

use common::{TempDir, quad_doc, write_glb};
use glam::DVec3;
use serde_json::json;
use space3d_core::{History, ImportNodes, Scene};
use space3d_io::{ImportedModel, ModelConvention, UpAxis, import_model, import_model_with};

fn perspective(yfov: f64) -> serde_json::Value {
    json!({"type": "perspective", "perspective": {"yfov": yfov, "znear": 0.1}})
}

/// A quad plus cameras: an orthographic one first, then a perspective one under a moved and
/// turned parent (a quarter turn about Y: the camera's -Z becomes -X), then a second perspective.
fn write_cameras(path: &std::path::Path) {
    let (mut doc, bin) = quad_doc(4, &[0, 1, 2, 0, 2, 3]);
    doc["cameras"] = json!([
        {"type": "orthographic", "orthographic": {"xmag": 1, "ymag": 1, "znear": 0.1, "zfar": 10}},
        perspective(0.5),
        perspective(1.0),
    ]);
    let half = std::f64::consts::FRAC_1_SQRT_2;
    doc["nodes"] = json!([
        {"name": "panel", "mesh": 0},
        {"name": "ortho", "camera": 0},
        {"name": "rig", "translation": [10, 0, 0], "rotation": [0, half, 0, half], "children": [3, 4]},
        {"name": "main", "camera": 1, "translation": [0, 2, 5]},
        {"name": "spare", "camera": 2},
    ]);
    doc["scenes"] = json!([{"nodes": [0, 1, 2]}]);
    write_glb(path, doc, &bin);
}

fn near(a: DVec3, b: DVec3) -> bool {
    (a - b).length() < 1e-5
}

#[test]
fn the_first_perspective_camera_is_read_in_world_space() {
    let dir = TempDir::new("cam-world");
    let path = dir.path("cams.glb");
    write_cameras(&path);
    let model = import_model(&path).unwrap();
    let camera = model.camera.expect("a camera");
    // Parent: turned a quarter about Y (x -> -z, z -> x), then moved 10 along X.
    // Child at (0, 2, 5) -> world (5 + 10, 2, 0); its -Z (0, 0, -1) -> (-1, 0, 0).
    assert!(
        near(camera.eye, DVec3::new(15.0, 2.0, 0.0)),
        "{:?}",
        camera.eye
    );
    assert!(near(camera.forward, DVec3::NEG_X), "{:?}", camera.forward);
    assert!((camera.yfov.unwrap() - 0.5).abs() < 1e-6);
    assert!(model.summary.view_camera);
    assert_eq!(
        model.summary.ignored_cameras, 2,
        "the orthographic and the spare one"
    );
}

#[test]
fn the_files_units_and_up_axis_apply_to_the_camera() {
    let dir = TempDir::new("cam-units");
    let path = dir.path("cams.glb");
    write_cameras(&path);
    let convention = ModelConvention {
        unit: 0.01,
        up: UpAxis::Z,
    };
    let camera = import_model_with(&path, &convention)
        .unwrap()
        .camera
        .unwrap();
    // File (15, 2, 0) cm, Z up: scene (x, z, -y) * 0.01 = (0.15, 0, -0.02).
    assert!(
        near(camera.eye, DVec3::new(0.15, 0.0, -0.02)),
        "{:?}",
        camera.eye
    );
    // File forward (-1, 0, 0) -> (-1, 0, 0).
    assert!(near(camera.forward, DVec3::NEG_X));
    assert!(
        (camera.yfov.unwrap() - 0.5).abs() < 1e-6,
        "an angle has no unit"
    );
}

#[test]
fn no_perspective_camera_means_no_view_change() {
    let dir = TempDir::new("cam-none");
    let path = dir.path("ortho.glb");
    let (mut doc, bin) = quad_doc(4, &[0, 1, 2, 0, 2, 3]);
    doc["cameras"] = json!([
        {"type": "orthographic", "orthographic": {"xmag": 1, "ymag": 1, "znear": 0.1, "zfar": 10}},
    ]);
    doc["nodes"] = json!([{"mesh": 0}, {"camera": 0}]);
    doc["scenes"] = json!([{"nodes": [0, 1]}]);
    write_glb(&path, doc, &bin);
    let model = import_model(&path).unwrap();
    assert!(model.camera.is_none());
    assert_eq!(
        (model.summary.view_camera, model.summary.ignored_cameras),
        (false, 1)
    );
}

fn bring_in(model: ImportedModel, scene: &mut Scene, history: &mut History) {
    let mut command = ImportNodes::new(scene, model.roots, model.materials).unwrap();
    if let Some(yfov) = model.camera.and_then(|c| c.yfov) {
        command = command.with_yfov(yfov);
    }
    history.execute(scene, command).unwrap();
}

#[test]
fn the_field_of_view_sets_the_lens_in_the_same_undo_step() {
    let dir = TempDir::new("cam-lens");
    let path = dir.path("cams.glb");
    write_cameras(&path);
    let mut scene = Scene::new();
    let mut history = History::default();
    let before = *scene.lens();
    bring_in(import_model(&path).unwrap(), &mut scene, &mut history);
    // 24 mm sensor height: focal = 12 / tan(yfov / 2).
    let expected = 12.0 / (0.25f64).tan();
    assert!((f64::from(scene.lens().focal_mm) - expected).abs() < 1e-3);
    assert_eq!(
        scene.lens().f_stop,
        before.f_stop,
        "only the focal length changes"
    );

    history.undo(&mut scene).unwrap();
    assert_eq!(*scene.lens(), before, "one undo puts the lens back too");
    assert!(scene.is_empty());
    history.redo(&mut scene).unwrap();
    assert!((f64::from(scene.lens().focal_mm) - expected).abs() < 1e-3);
}

#[test]
fn a_field_of_view_outside_the_lens_range_is_brought_to_its_end() {
    let dir = TempDir::new("cam-clamp");
    let mut scene = Scene::new();
    let mut history = History::default();
    let path = dir.path("cams.glb");
    // 170 degrees would need a ~1 mm focal length.
    let (mut doc, bin) = quad_doc(4, &[0, 1, 2, 0, 2, 3]);
    doc["cameras"] = json!([perspective(170f64.to_radians())]);
    doc["nodes"] = json!([{"mesh": 0}, {"camera": 0}]);
    doc["scenes"] = json!([{"nodes": [0, 1]}]);
    write_glb(&path, doc, &bin);
    bring_in(import_model(&path).unwrap(), &mut scene, &mut history);
    assert_eq!(scene.lens().focal_mm, 10.0);

    // A bogus angle leaves the lens alone.
    let mut scene = Scene::new();
    let mut history = History::default();
    let mut model = import_model(&path).unwrap();
    model.camera.as_mut().unwrap().yfov = Some(f64::NAN);
    let before = *scene.lens();
    let command = ImportNodes::new(&mut scene, model.roots, model.materials)
        .unwrap()
        .with_yfov(f64::NAN);
    history.execute(&mut scene, command).unwrap();
    assert_eq!(*scene.lens(), before);
}
