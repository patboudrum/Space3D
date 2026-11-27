//! Tests of `image_export`.

use std::path::PathBuf;

use egui::RawInput;

use super::*;
use crate::{GpuSummary, Layouts};

fn shell() -> (egui::Context, Shell) {
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    (ctx, Shell::new(Layouts::default(), gpu))
}

fn frame(ctx: &egui::Context, shell: &mut Shell) {
    let mut output = ctx.run_ui(RawInput::default(), |ui| shell.show(ui));
    output.textures_delta.clear();
}

#[test]
fn the_dialog_proposes_a_png_in_the_projects_folder() {
    let (ctx, mut shell) = shell();
    shell.set_projects_dir(Some(PathBuf::from("/proj")));
    shell.open_image_dialog();
    frame(&ctx, &mut shell);
    let text = &shell.files.image.dialog.as_ref().expect("dialog open").text;
    assert!(
        text.starts_with("/proj/") && text.ends_with(".png"),
        "{text}"
    );
    assert_eq!(shell.take_image_request(), None);
}

#[test]
fn a_path_without_extension_becomes_a_png_in_the_projects_folder() {
    let (_, mut shell) = shell();
    shell.set_projects_dir(Some(PathBuf::from("/proj")));
    assert_eq!(
        shell.image_path("scene"),
        Some(PathBuf::from("/proj/scene.png"))
    );
    assert_eq!(
        shell.image_path("/tmp/a.png"),
        Some(PathBuf::from("/tmp/a.png"))
    );
    assert_eq!(shell.image_path("  "), None);
}

#[test]
fn enter_asks_the_application_for_the_chosen_size() {
    let (ctx, mut shell) = shell();
    shell.set_projects_dir(Some(PathBuf::from("/proj")));
    shell.open_image_dialog();
    shell.files.image.dialog.as_mut().unwrap().size = 2;
    shell.files.image.dialog.as_mut().unwrap().text = "ciel".into();
    // The dialog is accepted through its own state (the Enter key needs a focused field).
    let d = shell.files.image.dialog.take().unwrap();
    shell.files.image.size = d.size;
    shell.files.image.request = Some(ImageRequest {
        path: shell.image_path(&d.text).unwrap(),
        size: IMAGE_SIZES[d.size],
        passes: chosen(&d.passes),
    });
    frame(&ctx, &mut shell);
    let request = shell.take_image_request().expect("a request");
    assert_eq!(request.size, [7680, 4320]);
    assert_eq!(
        request.passes,
        [ImagePass::Beauty],
        "the picture alone by default"
    );
    assert_eq!(request.path, PathBuf::from("/proj/ciel.png"));
    assert_eq!(shell.take_image_request(), None, "taken once");
    // The size is remembered for the next time.
    shell.open_image_dialog();
    assert_eq!(shell.files.image.dialog.as_ref().unwrap().size, 2);
}

#[test]
fn the_ticked_passes_are_asked_for_in_dialog_order_and_remembered() {
    let (ctx, mut shell) = shell();
    shell.open_image_dialog();
    let ticked = [true, true, false, false, true, true];
    shell.files.image.dialog.as_mut().unwrap().passes = ticked;
    assert_eq!(
        chosen(&ticked),
        [
            ImagePass::Beauty,
            ImagePass::Depth,
            ImagePass::Id,
            ImagePass::Ao
        ]
    );
    // The dialog keeps the choice when it is drawn again, and the next one starts from it.
    frame(&ctx, &mut shell);
    assert_eq!(shell.files.image.passes, ticked);
    shell.files.image.dialog = None;
    shell.open_image_dialog();
    assert_eq!(shell.files.image.dialog.as_ref().unwrap().passes, ticked);
}

#[test]
fn progress_cancel_and_results_reach_the_status_bar() {
    let (ctx, mut shell) = shell();
    shell.set_image_progress(Some(0.4));
    frame(&ctx, &mut shell);
    assert!(!shell.take_image_cancel());
    shell.files.image.cancel = true;
    assert!(shell.take_image_cancel());
    assert!(!shell.take_image_cancel(), "taken once");

    shell.image_cancelled();
    assert_eq!(shell.files.image.progress, None);
    assert!(shell.notice.is_some());
    shell.image_failed(crate::TileFailure::Write(std::io::Error::other(
        "disk full",
    )));
    assert!(
        shell
            .edit_error
            .as_deref()
            .is_some_and(|e| e.contains("disk full"))
    );
    shell.image_exported(Path::new("/tmp/ciel.png"), [7680, 4320]);
    let notice = shell.notice.clone().unwrap();
    assert!(
        notice.contains("ciel.png") && notice.contains("7680"),
        "{notice}"
    );
    assert_eq!(shell.edit_error, None);
}
