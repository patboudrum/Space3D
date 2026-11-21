//! The "export the current view as a camera" box of the export dialog.

use egui::{Key, Modifiers};
use glam::DVec3;
use space3d_core::NodeId;
use space3d_io::ModelConvention;

use super::tests::{edit, frame, shell, temp_dir};
use super::*;
use crate::ViewportView;

/// A view standing at (3, 2, 5), looking at the origin, with a vertical field of view of 0.8 rad.
fn view() -> ViewportView {
    let forward = DVec3::new(-3.0, -2.0, -5.0).normalize();
    let right = forward.cross(DVec3::Y).normalize();
    ViewportView {
        eye: DVec3::new(3.0, 2.0, 5.0),
        right,
        up: right.cross(forward),
        forward,
        tan_half_fov: 0.4f64.tan(),
    }
}

/// Opens the export dialog on `file`, ticks the boxes given, accepts, and returns the request.
fn ask(
    ctx: &egui::Context,
    shell: &mut Shell,
    file: &str,
    (selection, with_view): (Option<NodeId>, bool),
) -> Option<FileRequest> {
    shell.selection = selection;
    shell.open_path_dialog(PathMode::Export);
    let Some(Dialog::Path(d)) = &mut shell.files.dialog else {
        panic!("expected a path dialog");
    };
    assert!(!d.with_view, "unchecked by default");
    d.text = file.into();
    d.selection_only = selection.is_some();
    d.with_view = with_view;
    frame(ctx, shell, None);
    frame(ctx, shell, None);
    frame(ctx, shell, Some((Key::Enter, Modifiers::NONE)));
    shell.take_file_request()
}

#[test]
fn the_view_is_only_written_when_the_box_is_ticked() {
    let (ctx, mut shell) = shell();
    let dir = temp_dir("view-export");
    shell.set_projects_dir(Some(dir.clone()));
    edit(&mut shell);
    shell.set_viewport_view(view());

    let plain = ask(&ctx, &mut shell, "a.glb", (None, false));
    assert_eq!(
        plain,
        Some(FileRequest::Export(
            dir.join("a.glb"),
            ModelConvention::SCENE,
            None
        )),
        "a view exists but the box is not ticked"
    );

    let Some(FileRequest::Export(path, _, Some(camera))) =
        ask(&ctx, &mut shell, "a.gltf", (None, true))
    else {
        panic!("a camera is expected");
    };
    assert_eq!(path, dir.join("a.gltf"));
    let want = view();
    assert_eq!(camera.eye, want.eye);
    assert_eq!(camera.forward, want.forward);
    assert_eq!(camera.up, want.up);
    assert!((camera.yfov - 0.8).abs() < 1e-12, "{}", camera.yfov);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_view_follows_a_selection_export_too() {
    let (ctx, mut shell) = shell();
    let dir = temp_dir("view-selection");
    shell.set_projects_dir(Some(dir.clone()));
    edit(&mut shell);
    let node = shell.scene().walk()[0].0;
    shell.set_viewport_view(view());
    let request = ask(&ctx, &mut shell, "part.glb", (Some(node), true));
    assert_eq!(
        request,
        Some(FileRequest::ExportSelection(
            dir.join("part.glb"),
            node,
            ModelConvention::SCENE,
            Some(view().export_camera())
        ))
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_obj_or_a_missing_view_writes_no_camera() {
    let (ctx, mut shell) = shell();
    let dir = temp_dir("view-none");
    shell.set_projects_dir(Some(dir.clone()));
    edit(&mut shell);
    // No view drawn yet.
    let request = ask(&ctx, &mut shell, "a.glb", (None, true));
    assert_eq!(
        request,
        Some(FileRequest::Export(
            dir.join("a.glb"),
            ModelConvention::SCENE,
            None
        )),
        "no view yet: nothing to write"
    );
    // A view, but an OBJ cannot hold a camera, whatever the case of the extension.
    shell.set_viewport_view(view());
    for file in ["a.obj", "a.OBJ"] {
        let request = ask(&ctx, &mut shell, file, (None, true));
        assert_eq!(
            request,
            Some(FileRequest::Export(
                dir.join(file),
                ModelConvention::SCENE,
                None
            )),
            "{file}"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_box_is_unchecked_again_each_time_the_dialog_opens() {
    let (ctx, mut shell) = shell();
    let dir = temp_dir("view-reopen");
    shell.set_projects_dir(Some(dir.clone()));
    edit(&mut shell);
    shell.set_viewport_view(view());
    // `ask` asserts the default is off at each opening, after a request that ticked it.
    assert!(matches!(
        ask(&ctx, &mut shell, "a.glb", (None, true)),
        Some(FileRequest::Export(_, _, Some(_)))
    ));
    assert!(matches!(
        ask(&ctx, &mut shell, "b.glb", (None, false)),
        Some(FileRequest::Export(_, _, None))
    ));
    let _ = std::fs::remove_dir_all(dir);
}
