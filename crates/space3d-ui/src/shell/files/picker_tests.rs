//! Native file pickers (ADR-0160): what is asked of the application, what the answers do, and
//! the fallback to the built-in path window.

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};

use egui::{Event, Key, Modifiers, RawInput};
use space3d_platform::dialog::PickKind;

use super::super::Guarded;
use super::*;
use crate::outliner::EditRequest;
use crate::{GpuSummary, Layouts};

fn shell(native: bool) -> (egui::Context, Shell) {
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.set_native_dialogs(native);
    shell.set_projects_dir(Some(PathBuf::from("/data/projects")));
    (ctx, shell)
}

fn frame(ctx: &egui::Context, shell: &mut Shell, key: Option<(Key, Modifiers)>) {
    let mut input = RawInput::default();
    if let Some((key, modifiers)) = key {
        input.events.push(Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
    }
    let mut output = ctx.run_ui(input, |ui| shell.show(ui));
    output.textures_delta.clear();
}

fn ctrl(key: Key) -> Option<(Key, Modifiers)> {
    let mods = Modifiers {
        ctrl: true,
        command: true,
        ..Modifiers::default()
    };
    Some((key, mods))
}

/// What the shell asked for, which must be a picker.
fn asked(shell: &mut Shell) -> PickSpec {
    match shell.take_file_request() {
        Some(FileRequest::Pick(spec)) => spec,
        other => panic!("expected a picker request, got {other:?}"),
    }
}

/// The application opens the picker the shell asked for; the returned sender is the user.
fn attach(shell: &mut Shell) -> Sender<PickOutcome> {
    let (sender, receiver) = mpsc::channel();
    shell.picker_opened(receiver);
    sender
}

fn dialog_text(shell: &Shell) -> String {
    match &shell.files.dialog {
        Some(Dialog::Path(d)) => d.text.clone(),
        other => panic!("expected a path dialog, got {other:?}"),
    }
}

#[test]
fn open_goes_straight_to_the_system_picker() {
    let (ctx, mut shell) = shell(true);
    frame(&ctx, &mut shell, ctrl(Key::O));
    let spec = asked(&mut shell);
    assert_eq!(spec.kind, PickKind::Open);
    assert_eq!(spec.title, "Ouvrir un projet");
    assert_eq!(spec.directory, Some(PathBuf::from("/data/projects/")));
    assert_eq!(spec.file_name, None);
    assert_eq!(spec.filters.len(), 1);
    assert_eq!(spec.filters[0].extensions, ["space3d"]);
    assert!(shell.files.dialog.is_none(), "no built-in window");
    assert!(shell.picking_file());
}

#[test]
fn without_system_pickers_the_path_window_is_used() {
    let (ctx, mut shell) = shell(false);
    frame(&ctx, &mut shell, ctrl(Key::O));
    assert!(shell.take_file_request().is_none());
    assert!(!shell.picking_file());
    assert!(matches!(shell.files.dialog, Some(Dialog::Path(_))));
}

#[test]
fn save_as_proposes_the_folder_and_the_name() {
    let (ctx, mut shell) = shell(true);
    let both = Modifiers::COMMAND | Modifiers::SHIFT;
    frame(&ctx, &mut shell, Some((Key::S, both)));
    let spec = asked(&mut shell);
    assert_eq!(spec.kind, PickKind::Save);
    assert_eq!(spec.title, "Enregistrer le projet sous");
    assert_eq!(spec.directory, Some(PathBuf::from("/data/projects")));
    assert_eq!(spec.file_name.as_deref(), Some("sans-titre.space3d"));
}

#[test]
fn the_models_dialogs_list_every_format() {
    let start = PathBuf::from("/m/ship.glb");
    let export = pick_spec(PathMode::Export, &start);
    assert_eq!(export.kind, PickKind::Save);
    assert_eq!(export.file_name.as_deref(), Some("ship.glb"));
    assert_eq!(export.directory, Some(PathBuf::from("/m")));
    assert_eq!(
        export.filters[0].extensions,
        ["glb", "gltf", "obj", "stl", "ply"]
    );
    // A file to read is chosen by the user: only the folder is proposed.
    let import = pick_spec(PathMode::Import, &start);
    assert_eq!(import.kind, PickKind::Open);
    assert_eq!(import.file_name, None);
    assert_eq!(import.directory, Some(PathBuf::from("/m")));
    assert_eq!(import.filters, export.filters);
}

#[test]
fn nothing_typed_proposes_no_folder() {
    let spec = pick_spec(PathMode::SaveAs, &PathBuf::new());
    assert_eq!((spec.directory, spec.file_name), (None, None));
}

#[test]
fn a_chosen_project_is_opened_once_the_picker_answers() {
    let (ctx, mut shell) = shell(true);
    frame(&ctx, &mut shell, ctrl(Key::O));
    asked(&mut shell);
    let user = attach(&mut shell);
    frame(&ctx, &mut shell, None);
    assert!(shell.picking_file(), "still waiting");
    assert!(shell.take_file_request().is_none());

    user.send(PickOutcome::Picked("/data/projects/a.space3d".into()))
        .unwrap();
    frame(&ctx, &mut shell, None);
    assert!(!shell.picking_file());
    assert_eq!(
        shell.take_file_request(),
        Some(FileRequest::Open("/data/projects/a.space3d".into()))
    );
}

#[test]
fn a_saved_project_gets_its_extension_unless_the_user_chose_one() {
    for (picked, expected) in [
        ("/p/ship", "/p/ship.space3d"),
        ("/p/ship.s3d", "/p/ship.s3d"),
    ] {
        let (ctx, mut shell) = shell(true);
        shell.open_path_dialog(PathMode::SaveAs);
        asked(&mut shell);
        attach(&mut shell)
            .send(PickOutcome::Picked(picked.into()))
            .unwrap();
        frame(&ctx, &mut shell, None);
        assert_eq!(
            shell.take_file_request(),
            Some(FileRequest::Save(PathBuf::from(expected)))
        );
    }
}

#[test]
fn closing_the_picker_changes_nothing() {
    let (ctx, mut shell) = shell(true);
    frame(&ctx, &mut shell, ctrl(Key::O));
    asked(&mut shell);
    attach(&mut shell).send(PickOutcome::Cancelled).unwrap();
    frame(&ctx, &mut shell, None);
    assert!(!shell.picking_file());
    assert!(shell.take_file_request().is_none());
    assert!(shell.files.dialog.is_none());
    assert!(shell.files.native, "the picker works: keep using it");
}

#[test]
fn no_system_dialog_falls_back_to_the_path_window_for_good() {
    let (ctx, mut shell) = shell(true);
    frame(&ctx, &mut shell, ctrl(Key::O));
    asked(&mut shell);
    attach(&mut shell).send(PickOutcome::Unavailable).unwrap();
    frame(&ctx, &mut shell, None);
    assert!(!shell.picking_file());
    assert!(matches!(shell.files.dialog, Some(Dialog::Path(_))));
    assert_eq!(
        shell.notice.as_deref(),
        Some(strings::picker_unavailable().as_str())
    );
    assert!(!shell.files.native);
}

#[test]
fn a_picker_that_cannot_start_falls_back_and_says_why() {
    let (_, mut shell) = shell(true);
    shell.open_path_dialog(PathMode::Open);
    asked(&mut shell);
    shell.picker_failed(FileFailure::WorkerStopped);
    assert!(!shell.picking_file());
    assert!(matches!(shell.files.dialog, Some(Dialog::Path(_))));
    assert!(shell.edit_error.is_some());
    assert!(!shell.files.native);
}

#[test]
fn a_picker_that_dies_is_reported() {
    let (ctx, mut shell) = shell(true);
    shell.open_path_dialog(PathMode::Open);
    asked(&mut shell);
    drop(attach(&mut shell));
    frame(&ctx, &mut shell, None);
    assert!(!shell.picking_file());
    assert!(shell.edit_error.is_some());
    assert!(shell.take_file_request().is_none());
}

#[test]
fn nothing_else_starts_while_a_picker_is_up() {
    let (ctx, mut shell) = shell(true);
    shell.files.mark_dirty();
    shell.open_path_dialog(PathMode::Open);
    asked(&mut shell);
    let _user = attach(&mut shell); // the dialog stays up
    for key in [Key::O, Key::N, Key::S] {
        frame(&ctx, &mut shell, ctrl(key));
    }
    shell.begin(Guarded::New);
    shell.open_path_dialog(PathMode::Export);
    assert!(shell.take_file_request().is_none(), "no second picker");
    assert!(
        shell.files.dialog.is_none(),
        "no window under the modal: {:?}",
        shell.files.dialog
    );
    assert!(shell.picking_file());
}

#[test]
fn a_dirty_project_asks_before_the_picker_opens() {
    let (ctx, mut shell) = shell(true);
    shell.files.mark_dirty();
    frame(&ctx, &mut shell, ctrl(Key::O));
    assert!(matches!(
        shell.files.dialog,
        Some(Dialog::Confirm(Guarded::Open))
    ));
    assert!(shell.take_file_request().is_none());
    shell.files.dialog = None;
    shell.run(Guarded::Open); // "Discard changes"
    assert_eq!(asked(&mut shell).kind, PickKind::Open);
}

#[test]
fn browse_fills_the_import_path_and_keeps_the_options() {
    let (ctx, mut shell) = shell(true);
    shell.open_path_dialog(PathMode::Import);
    assert!(
        shell.take_file_request().is_none(),
        "the options window comes first"
    );
    let Some(Dialog::Path(dialog)) = &mut shell.files.dialog else {
        panic!("expected the import window");
    };
    dialog.browse = true; // what the "Browse…" button does
    dialog.convention.unit = 0.01;
    frame(&ctx, &mut shell, None);
    let spec = asked(&mut shell);
    assert_eq!(spec.kind, PickKind::Open);
    assert_eq!(spec.title, "Importer un modèle");

    attach(&mut shell)
        .send(PickOutcome::Picked("/m/hull.obj".into()))
        .unwrap();
    frame(&ctx, &mut shell, None);
    assert_eq!(dialog_text(&shell), "/m/hull.obj");
    let Some(Dialog::Path(dialog)) = &shell.files.dialog else {
        panic!("the window stays open");
    };
    assert_eq!(dialog.convention.unit, 0.01, "options are kept");
    assert!(!dialog.browse);
}

#[test]
fn browse_starts_from_the_text_of_the_export_window() {
    let (ctx, mut shell) = shell(true);
    shell.open_path_dialog(PathMode::Export);
    let Some(Dialog::Path(dialog)) = &mut shell.files.dialog else {
        panic!("expected the export window");
    };
    dialog.text = "/out/station.gltf".into();
    dialog.browse = true;
    frame(&ctx, &mut shell, None);
    let spec = asked(&mut shell);
    assert_eq!(spec.kind, PickKind::Save);
    assert_eq!(spec.directory, Some(PathBuf::from("/out")));
    assert_eq!(spec.file_name.as_deref(), Some("station.gltf"));
}

#[test]
fn an_answer_for_a_closed_window_is_dropped() {
    let (ctx, mut shell) = shell(true);
    shell.open_path_dialog(PathMode::Export);
    let Some(Dialog::Path(dialog)) = &mut shell.files.dialog else {
        panic!("expected the export window");
    };
    dialog.browse = true;
    frame(&ctx, &mut shell, None);
    asked(&mut shell);
    let user = attach(&mut shell);
    shell.files.dialog = None; // the user closed the window meanwhile
    user.send(PickOutcome::Picked("/x.glb".into())).unwrap();
    frame(&ctx, &mut shell, None);
    assert!(shell.files.dialog.is_none());
    assert!(shell.take_file_request().is_none());
}

#[test]
fn an_image_picker_asks_for_png_files_and_loads_the_one_picked() {
    use space3d_core::{MaterialTarget, NodeKind, PrimitiveKind};
    let (ctx, mut shell) = shell(true);
    shell.apply(EditRequest::Add {
        kind: NodeKind::Mesh(PrimitiveKind::Cube),
        parent: None,
    });
    let node = shell.selection().unwrap();
    shell.apply(EditRequest::AddMaterial(vec![MaterialTarget::object(node)]));
    let material = shell.scene().materials().last().unwrap().0;

    shell.apply(EditRequest::PickImage(material));
    let spec = asked(&mut shell);
    assert_eq!(spec.kind, PickKind::Open);
    assert_eq!(spec.filters.len(), 1);
    assert_eq!(spec.filters[0].extensions, ["png"]);
    assert!(shell.picking_file());

    // Cancelling leaves nothing to load; picking a file starts reading it.
    let user = attach(&mut shell);
    user.send(PickOutcome::Cancelled).unwrap();
    frame(&ctx, &mut shell, None);
    assert!(!shell.loading_image() && shell.edit_error.is_none());

    shell.apply(EditRequest::PickImage(material));
    asked(&mut shell);
    let user = attach(&mut shell);
    user.send(PickOutcome::Picked(PathBuf::from("/nowhere/plates.png")))
        .unwrap();
    frame(&ctx, &mut shell, None);
    assert!(shell.loading_image(), "the picked file is being read");
}

#[test]
fn without_a_system_picker_an_image_goes_through_the_path_window() {
    let (_ctx, mut shell) = shell(false);
    let material = {
        use space3d_core::{MaterialTarget, NodeKind, PrimitiveKind};
        shell.apply(EditRequest::Add {
            kind: NodeKind::Mesh(PrimitiveKind::Cube),
            parent: None,
        });
        let node = shell.selection().unwrap();
        shell.apply(EditRequest::AddMaterial(vec![MaterialTarget::object(node)]));
        shell.scene().materials().last().unwrap().0
    };
    shell.apply(EditRequest::PickImage(material));
    assert!(shell.take_file_request().is_none());
    assert!(matches!(&shell.files.dialog, Some(Dialog::Path(d)) if d.mode == PathMode::Image));
}
