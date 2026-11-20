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
