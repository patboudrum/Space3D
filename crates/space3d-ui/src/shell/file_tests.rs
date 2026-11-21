//! File menu behaviour: dirty tracking, dialogs, requests handed to the application.

use std::path::PathBuf;

use egui::{Event, Key, Modifiers, RawInput};
use space3d_core::{AddNode, History, NodeId, NodeKind, PrimitiveKind, Scene};

use super::*;
use crate::{GpuSummary, Layouts, outliner::EditRequest};

pub(super) fn shell() -> (egui::Context, Shell) {
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    (ctx, Shell::new(Layouts::default(), gpu))
}

pub(super) fn frame(ctx: &egui::Context, shell: &mut Shell, key: Option<(Key, Modifiers)>) {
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

fn ctrl() -> Modifiers {
    Modifiers {
        ctrl: true,
        command: true,
        ..Modifiers::default()
    }
}

pub(super) fn edit(shell: &mut Shell) {
    shell.apply(EditRequest::Add {
        kind: NodeKind::Mesh(PrimitiveKind::Cube),
        parent: None,
    });
}

pub(super) fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("space3d-ui-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn dialog_text(shell: &Shell) -> String {
    match &shell.files.dialog {
        Some(Dialog::Path(d)) => d.text.clone(),
        other => panic!("expected a path dialog, got {other:?}"),
    }
}

#[test]
fn fresh_project_is_untitled_and_clean() {
    let (_, mut shell) = shell();
    assert_eq!(shell.title(), "Sans titre — Space3D");
    assert!(!shell.has_unsaved_changes());
    shell.undo(); // nothing to undo: must not dirty the project
    shell.redo();
    assert!(!shell.has_unsaved_changes());
}

#[test]
fn edits_undo_and_redo_mark_the_project_dirty() {
    let (_, mut shell) = shell();
    edit(&mut shell);
    assert!(shell.has_unsaved_changes());
    assert_eq!(shell.title(), "Sans titre* — Space3D");
    shell.project_saved(PathBuf::from("/x/ship.space3d"));
    assert_eq!(shell.title(), "ship — Space3D");
    shell.undo();
    assert!(shell.has_unsaved_changes(), "undo is a change too");
    shell.project_saved(PathBuf::from("/x/ship.space3d"));
    shell.apply(EditRequest::Select(None));
    assert!(!shell.has_unsaved_changes(), "selection is not a change");
}

#[test]
fn failed_edit_does_not_dirty() {
    let (_, mut shell) = shell();
    let ghost = shell.scene.allocate_id();
    shell.apply(EditRequest::Remove(ghost));
    assert!(!shell.has_unsaved_changes());
}

#[test]
fn ctrl_s_on_an_untitled_project_asks_for_a_path() {
    let (ctx, mut shell) = shell();
    shell.set_projects_dir(Some(PathBuf::from("/proj")));
    frame(&ctx, &mut shell, Some((Key::S, ctrl())));
    assert!(shell.take_file_request().is_none());
    assert_eq!(dialog_text(&shell), "/proj/sans-titre.space3d");
}

#[test]
fn ctrl_s_on_a_known_project_saves_directly() {
    let (ctx, mut shell) = shell();
    shell.project_saved(PathBuf::from("/x/ship.space3d"));
    frame(&ctx, &mut shell, Some((Key::S, ctrl())));
    assert_eq!(
        shell.take_file_request(),
        Some(FileRequest::Save(PathBuf::from("/x/ship.space3d")))
    );
    assert!(shell.files.dialog.is_none());
    let shift = Modifiers {
        shift: true,
        ..ctrl()
    };
    frame(&ctx, &mut shell, Some((Key::S, shift)));
    assert_eq!(
        dialog_text(&shell),
        "/x/ship.space3d",
        "Save As starts from the current file"
    );
}

#[test]
fn enter_in_the_dialog_requests_the_save() {
    let (ctx, mut shell) = shell();
    shell.set_projects_dir(Some(temp_dir("enter")));
    shell.save();
    if let Some(Dialog::Path(d)) = &mut shell.files.dialog {
        d.text = "ship".into(); // relative, no extension
    }
    frame(&ctx, &mut shell, None); // focus the text field
    frame(&ctx, &mut shell, None);
    frame(&ctx, &mut shell, Some((Key::Enter, Modifiers::NONE)));
    let dir = shell.files.projects_dir.clone().unwrap();
    assert_eq!(
        shell.take_file_request(),
        Some(FileRequest::Save(dir.join("ship.space3d")))
    );
    assert!(shell.files.dialog.is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn escape_cancels_a_dialog() {
    let (ctx, mut shell) = shell();
    shell.save();
    frame(&ctx, &mut shell, None);
    frame(&ctx, &mut shell, Some((Key::Escape, Modifiers::NONE)));
    assert!(shell.files.dialog.is_none());
    assert!(shell.take_file_request().is_none());
}

#[test]
fn open_dialog_lists_the_projects_of_the_folder() {
    let dir = temp_dir("list");
    for name in ["b.space3d", "a.space3d", "notes.txt"] {
        std::fs::write(dir.join(name), "").unwrap();
    }
    let (_, mut shell) = shell();
    shell.set_projects_dir(Some(dir.clone()));
    shell.begin(Guarded::Open);
    let Some(Dialog::Path(d)) = &shell.files.dialog else {
        panic!("no dialog");
    };
    let names: Vec<_> = d.found.iter().map(|p| p.file_name().unwrap()).collect();
    assert_eq!(names, ["a.space3d", "b.space3d"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn new_and_open_ask_before_discarding_changes() {
    let (ctx, mut shell) = shell();
    edit(&mut shell);
    shell.begin(Guarded::New);
    assert!(matches!(
        shell.files.dialog,
        Some(Dialog::Confirm(Guarded::New))
    ));
    frame(&ctx, &mut shell, None);
    frame(&ctx, &mut shell, Some((Key::Escape, Modifiers::NONE)));
    assert!(shell.files.dialog.is_none());
    assert_eq!(shell.scene().len(), 2, "cancel keeps the work");
    assert!(shell.has_unsaved_changes());

    shell.run(Guarded::New); // what "Discard" does
    assert_eq!(shell.scene().len(), 1);
    assert!(!shell.has_unsaved_changes());
    assert_eq!(shell.history.undo_len(), 0);

    edit(&mut shell);
    shell.begin(Guarded::Open);
    assert!(matches!(
        shell.files.dialog,
        Some(Dialog::Confirm(Guarded::Open))
    ));
    shell.files.dialog = None;
    shell.run(Guarded::Open); // Discard, then the file picker
    assert!(matches!(shell.files.dialog, Some(Dialog::Path(_))));
}

#[test]
fn clean_project_is_replaced_without_asking() {
    let (_, mut shell) = shell();
    shell.begin(Guarded::New);
    assert!(shell.files.dialog.is_none());
}

#[test]
fn loading_a_project_resets_history_and_selection() {
    let (_, mut shell) = shell();
    edit(&mut shell);
    let mut scene = Scene::new();
    let id = scene.allocate_id();
    History::default()
        .execute(&mut scene, AddNode::new(id, "Loaded", NodeKind::Group))
        .unwrap();
    shell.project_loaded(scene, PathBuf::from("/x/loaded.space3d"));
    assert_eq!(shell.scene().len(), 1);
    assert_eq!(shell.selection, Some(id));
    assert_eq!(shell.history.undo_len(), 0);
    assert!(!shell.has_unsaved_changes());
    assert_eq!(shell.title(), "loaded — Space3D");
}

#[test]
fn file_errors_are_shown_and_keep_the_project() {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let (_, mut shell) = shell();
    edit(&mut shell);
    shell.file_failed(FileOp::Open, FileFailure::WorkerStopped);
    assert_eq!(
        shell.edit_error.as_deref(),
        Some("Could not open: The background reading stopped without answering.")
    );
    shell.file_failed(
        FileOp::Save,
        space3d_io::ProjectIoError::Io {
            path: PathBuf::from("/x/a.space3d"),
            source: std::io::ErrorKind::StorageFull.into(),
        },
    );
    assert_eq!(
        shell.edit_error.as_deref(),
        Some("Could not save: No space left on the device to write /x/a.space3d.")
    );
    assert_eq!(shell.scene().len(), 2);
    assert!(shell.has_unsaved_changes());
    shell.project_saved(PathBuf::from("/x/a.space3d"));
    assert!(shell.edit_error.is_none());
}

#[test]
fn quitting_a_clean_project_is_immediate_and_a_dirty_one_asks() {
    let (_, mut shell) = shell();
    assert!(shell.request_quit());
    shell.apply(EditRequest::Add {
        kind: NodeKind::Group,
        parent: None,
    });
    assert!(!shell.request_quit());
    assert!(shell.files.dialog.is_some());
    assert!(!shell.take_quit(), "nothing is confirmed yet");
    shell.run(Guarded::Quit); // what "Discard" does
    assert!(shell.take_quit());
    assert!(!shell.take_quit(), "reported once");
}

#[test]
fn import_and_export_dialogs_hand_the_right_request_to_the_app() {
    let (ctx, mut shell) = shell();
    let dir = temp_dir("models");
    shell.set_projects_dir(Some(dir.clone()));

    shell.open_path_dialog(PathMode::Export);
    assert_eq!(
        dialog_text(&shell),
        dir.join("sans-titre.glb").display().to_string(),
        "export proposes a glb in the projects folder"
    );
    if let Some(Dialog::Path(d)) = &mut shell.files.dialog {
        d.text = "ship".into(); // no extension: glb
    }
    frame(&ctx, &mut shell, None);
    frame(&ctx, &mut shell, None);
    frame(&ctx, &mut shell, Some((Key::Enter, Modifiers::NONE)));
    assert_eq!(
        shell.take_file_request(),
        Some(FileRequest::Export(
            dir.join("ship.glb"),
            ModelConvention::SCENE,
            None
        ))
    );

    shell.open_path_dialog(PathMode::Import);
    if let Some(Dialog::Path(d)) = &mut shell.files.dialog {
        d.text = "parts.OBJ".into(); // the format is told apart by the extension, any case
    }
    frame(&ctx, &mut shell, None);
    frame(&ctx, &mut shell, None);
    frame(&ctx, &mut shell, Some((Key::Enter, Modifiers::NONE)));
    assert_eq!(
        shell.take_file_request(),
        Some(FileRequest::Import(
            dir.join("parts.OBJ"),
            ModelConvention::SCENE
        ))
    );
    assert!(
        !shell.has_unsaved_changes(),
        "asking to import changes nothing yet"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn export_dialog_asks_for_the_selection_only_when_told_to_and_something_is_selected() {
    let (ctx, mut shell) = shell();
    let dir = temp_dir("selection-export");
    shell.set_projects_dir(Some(dir.clone()));
    edit(&mut shell);
    let node = shell.scene().walk()[0].0;

    let ask = |shell: &mut Shell, selection: Option<NodeId>, only: bool| {
        shell.selection = selection;
        shell.open_path_dialog(PathMode::Export);
        let Some(Dialog::Path(d)) = &mut shell.files.dialog else {
            panic!("expected a path dialog");
        };
        assert!(!d.selection_only, "the whole scene is the default");
        d.text = "part.obj".into();
        d.selection_only = only;
        frame(&ctx, shell, None);
        frame(&ctx, shell, None);
        frame(&ctx, shell, Some((Key::Enter, Modifiers::NONE)));
        shell.take_file_request()
    };
    assert_eq!(
        ask(&mut shell, Some(node), true),
        Some(FileRequest::ExportSelection(
            dir.join("part.obj"),
            node,
            ModelConvention::SCENE,
            None
        ))
    );
    assert_eq!(
        ask(&mut shell, Some(node), false),
        Some(FileRequest::Export(
            dir.join("part.obj"),
            ModelConvention::SCENE,
            None
        )),
        "box not ticked: everything"
    );
    assert_eq!(
        ask(&mut shell, None, true),
        Some(FileRequest::Export(
            dir.join("part.obj"),
            ModelConvention::SCENE,
            None
        )),
        "nothing selected: the box is disabled and ignored"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn import_and_export_dialogs_hand_over_the_unit_and_axis_and_remember_them() {
    use space3d_io::UpAxis;
    let (ctx, mut shell) = shell();
    let dir = temp_dir("convention");
    shell.set_projects_dir(Some(dir.clone()));
    edit(&mut shell);
    let cm_z = ModelConvention {
        unit: 0.01,
        up: UpAxis::Z,
    };
    let inches = ModelConvention {
        unit: 0.0254,
        up: UpAxis::Y,
    };

    let ask = |shell: &mut Shell, mode: PathMode, set: Option<ModelConvention>| {
        shell.open_path_dialog(mode);
        let Some(Dialog::Path(d)) = &mut shell.files.dialog else {
            panic!("expected a path dialog");
        };
        if let Some(convention) = set {
            d.convention = convention;
        }
        let shown = d.convention;
        d.text = "part.obj".into();
        frame(&ctx, shell, None);
        frame(&ctx, shell, None);
        frame(&ctx, shell, Some((Key::Enter, Modifiers::NONE)));
        (shown, shell.take_file_request())
    };
    let (start, _) = ask(&mut shell, PathMode::Import, None);
    assert_eq!(start, ModelConvention::SCENE, "metres, Y up by default");
    let (_, request) = ask(&mut shell, PathMode::Import, Some(cm_z));
    assert_eq!(
        request,
        Some(FileRequest::Import(dir.join("part.obj"), cm_z))
    );
    let (_, request) = ask(&mut shell, PathMode::Export, Some(inches));
    assert_eq!(
        request,
        Some(FileRequest::Export(dir.join("part.obj"), inches, None))
    );
    // Each direction remembers its own choice.
    let (again, _) = ask(&mut shell, PathMode::Import, None);
    assert_eq!(again, cm_z, "the import dialog reopens as it was left");
    let (again, _) = ask(&mut shell, PathMode::Export, None);
    assert_eq!(again, inches, "the export dialog too, independently");
    // A cancelled dialog keeps nothing.
    shell.open_path_dialog(PathMode::Import);
    let Some(Dialog::Path(d)) = &mut shell.files.dialog else {
        panic!("expected a path dialog");
    };
    d.convention = ModelConvention::SCENE;
    frame(&ctx, &mut shell, None);
    frame(&ctx, &mut shell, Some((Key::Escape, Modifiers::NONE)));
    let (again, _) = ask(&mut shell, PathMode::Import, None);
    assert_eq!(again, cm_z, "cancelling does not change the choice");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_unit_presets_are_recognised_by_their_value_only() {
    use super::super::convention_ui::UnitPreset;
    for preset in UnitPreset::ALL {
        assert_eq!(UnitPreset::of(preset.metres()), Some(preset));
    }
    assert_eq!(UnitPreset::of(0.01), Some(UnitPreset::Centimetre));
    assert_eq!(UnitPreset::of(0.0254), Some(UnitPreset::Inch));
    assert_eq!(UnitPreset::of(0.011), None, "custom");
    assert_eq!(UnitPreset::of(f64::NAN), None);
}
