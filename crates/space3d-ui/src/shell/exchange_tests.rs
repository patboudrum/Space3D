//! Importing and exporting models through the shell.

use std::path::PathBuf;

use space3d_io::{export_model, import_model};

use super::*;
use crate::shell::FileOp;
use crate::{GpuSummary, Layouts};

fn shell() -> Shell {
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    Shell::new(Layouts::default(), gpu)
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("space3d-ui-ex-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn an_exported_model_comes_back_as_one_undo_step() {
    let dir = temp_dir("roundtrip");
    let path = dir.join("starting.glb");
    let mut shell = shell();
    let summary = export_model(&path, shell.scene()).unwrap();
    shell.model_exported(&summary, &path);
    assert!(shell.notice.as_deref().unwrap().contains("starting.glb"));
    assert!(
        !shell.has_unsaved_changes(),
        "exporting does not touch the project"
    );

    let before = shell.scene().len();
    let model = import_model(&path).unwrap();
    shell.model_imported(model, &path);
    assert_eq!(shell.scene().len(), before + 1);
    assert!(shell.has_unsaved_changes());
    let selected = shell.selection().unwrap();
    assert_eq!(
        shell.scene().children(None).last(),
        Some(&selected),
        "the new object is selected"
    );
    let notice = shell.notice.clone().unwrap();
    assert!(
        notice.contains("starting.glb") && notice.contains("12"),
        "{notice}"
    );
    assert!(shell.edit_error.is_none());

    shell.undo();
    assert_eq!(
        shell.scene().len(),
        before,
        "one undo removes the whole import"
    );
    assert!(shell.notice.is_none(), "the next edit clears the message");
    shell.redo();
    assert_eq!(shell.scene().len(), before + 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn failures_are_reported_in_the_status_bar() {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let mut shell = shell();
    shell.notice = Some("old".into());
    let err = import_model(&PathBuf::from("/nonexistent/model.obj")).unwrap_err();
    shell.file_failed(FileOp::Import, err);
    let message = shell.edit_error.clone().unwrap();
    assert_eq!(
        message,
        "Could not import: File or folder not found: /nonexistent/model.obj"
    );
    assert_eq!(shell.scene().len(), 1, "nothing was added");

    shell.file_failed(FileOp::Export, space3d_io::ModelIoError::NothingToExport);
    assert_eq!(
        shell.edit_error.as_deref(),
        Some("Could not export: The scene holds no mesh to export.")
    );
}

fn drawn_frame(shell: &mut Shell) -> Option<crate::ViewportFrame> {
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 800.0),
        )),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| shell.show(ui));
    output.textures_delta.clear();
    shell.take_viewport_frame()
}

#[test]
fn an_import_brings_the_camera_to_the_new_object_once() {
    let dir = temp_dir("framing");
    let path = dir.join("far.glb");
    let mut shell = shell();
    let before = drawn_frame(&mut shell).expect("the viewport is visible");
    assert_eq!(before.frame_bounds, None, "nothing asked yet");

    // The starting scene's cube, moved a long way away, then exported and imported again.
    let moved = shell.scene().children(None)[0];
    let mut transform = shell.scene().node(moved).unwrap().transform;
    transform.translation = glam::DVec3::new(500.0, 0.0, 0.0);
    shell
        .history
        .execute(
            &mut shell.scene,
            space3d_core::SetTransform::new(moved, transform),
        )
        .unwrap();
    let only = space3d_io::export_selection(&path, shell.scene(), moved).unwrap();
    assert!(only.meshes > 0);
    let model = import_model(&path).unwrap();
    let existing = shell.scene().len();
    shell.model_imported(model, &path);
    assert_eq!(shell.scene().len(), existing + 1);

    let (lo, hi) = drawn_frame(&mut shell).unwrap().frame_bounds.unwrap();
    assert!(
        (lo.x - 499.0).abs() < 1.0 && (hi.x - 501.0).abs() < 1.0,
        "{lo} {hi}"
    );
    assert_eq!(
        drawn_frame(&mut shell).unwrap().frame_bounds,
        None,
        "asked once, not on every frame"
    );

    // A failed import leaves the camera alone.
    let err = import_model(&dir.join("missing.obj")).unwrap_err();
    shell.file_failed(FileOp::Import, err);
    assert_eq!(drawn_frame(&mut shell).unwrap().frame_bounds, None);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_imported_camera_gives_the_view_its_pose_once_instead_of_framing() {
    let dir = temp_dir("pose");
    let path = dir.join("cam.glb");
    let mut shell = shell();
    export_model(&path, shell.scene()).unwrap();
    drawn_frame(&mut shell).expect("the viewport is visible");

    let mut model = import_model(&path).unwrap();
    model.camera = Some(space3d_core::ImportedCamera {
        eye: glam::DVec3::new(3.0, 2.0, 8.0),
        forward: glam::DVec3::NEG_Z,
        yfov: Some(0.5),
    });
    shell.model_imported(model, &path);
    let focal = shell.scene().lens().focal_mm;
    assert!((f64::from(focal) - 12.0 / 0.25f64.tan()).abs() < 1e-3);

    let frame = drawn_frame(&mut shell).unwrap();
    let pose = frame.view_pose.expect("the file's camera");
    assert_eq!(pose.eye, glam::DVec3::new(3.0, 2.0, 8.0));
    assert!(pose.look_at.is_some(), "the model's middle sets the depth");
    assert_eq!(frame.frame_bounds, None, "the pose wins over framing");
    let again = drawn_frame(&mut shell).unwrap();
    assert_eq!((again.view_pose, again.frame_bounds), (None, None));

    shell.undo();
    assert_ne!(
        shell.scene().lens().focal_mm,
        focal,
        "undo restores the lens"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_imported_texture_joins_the_library_in_the_same_undo_step() {
    use space3d_core::{
        AddImage, AddMaterial, AssignMaterial, History, MaterialTarget, SceneImage,
    };

    // A cube whose material has a 2 x 1 picture as base map, written to a file.
    let dir = temp_dir("texture");
    let path = dir.join("skin.glb");
    let (mut source, mut history) = (space3d_core::Scene::new(), History::default());
    let cube = source.allocate_id();
    let kind = space3d_core::NodeKind::Mesh(space3d_core::PrimitiveKind::Cube);
    let add = space3d_core::AddNode::new(cube, "cube", kind);
    history.execute(&mut source, add).unwrap();
    let material = source.allocate_material_id();
    let look = space3d_core::Material::new("skin");
    history
        .execute(&mut source, AddMaterial::new(material, look))
        .unwrap();
    let image = SceneImage::new("skin.png", 2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]).unwrap();
    let id = source.allocate_image_id();
    let add = AddImage::new(id, image.clone()).used_by(material);
    history.execute(&mut source, add).unwrap();
    let paint = AssignMaterial::new(MaterialTarget::object(cube), Some(material));
    history.execute(&mut source, paint).unwrap();
    export_model(&path, &source).unwrap();

    let mut shell = shell();
    let model = import_model(&path).unwrap();
    shell.model_imported(model, &path);
    assert_eq!(shell.scene().image_count(), 1);
    let (id, got) = shell.scene().images().next().unwrap();
    assert_eq!(got, &image);
    assert!(
        shell
            .scene()
            .materials()
            .any(|(_, m)| m.base_map == Some(id))
    );
    let notice = shell.notice.clone().unwrap();
    assert!(notice.contains("texture"), "{notice}");

    shell.undo();
    assert_eq!(
        shell.scene().image_count(),
        0,
        "one undo takes the picture away"
    );
    shell.redo();
    assert_eq!(shell.scene().image_count(), 1);
    let _ = std::fs::remove_dir_all(dir);
}
