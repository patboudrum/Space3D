//! Importing a model off the interface thread (ADR-0161): a modal window while the worker reads,
//! the model added as one undo step when it arrives, errors reported, cancellation.

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};

use egui::{Event, Key, Modifiers, RawInput};
use glam::DVec3;
use space3d_io::{ModelIoError, export_model, import_model};

use super::super::boolean_tests::{frame, two_cubes};
use super::*;
use crate::outliner::EditRequest;

type Answer = Sender<ImportOutcome>;

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    ctx
}

/// A shell reading `name` for which the worker answers through the returned sender.
fn reading(shell: &mut Shell, name: &str) -> Answer {
    let (sender, receiver) = mpsc::channel();
    shell.model_loading(PathBuf::from(name), receiver);
    sender
}

/// A model file written from a shell's scene, read back.
fn some_model(name: &str) -> (ImportedModel, PathBuf) {
    let (shell, _, _) = two_cubes(DVec3::ONE);
    let dir = std::env::temp_dir().join(format!("space3d-ui-imp-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("two.glb");
    export_model(&path, shell.scene()).unwrap();
    (import_model(&path).unwrap(), path)
}

#[test]
fn the_scene_changes_only_when_the_worker_answers() {
    let (mut shell, _, _) = two_cubes(DVec3::ONE);
    let before = shell.scene_objects().len();
    let steps = shell.history.undo_len();
    let ctx = context();
    let (model, path) = some_model("arrives");
    let answer = reading(&mut shell, path.to_str().unwrap());
    assert!(shell.importing_model());

    frame(&ctx, &mut shell, None);
    frame(&ctx, &mut shell, None);
    assert!(shell.importing_model(), "still reading");
    assert_eq!(shell.scene_objects().len(), before);
    assert_eq!(shell.history.undo_len(), steps);

    answer.send(Ok(model)).unwrap();
    frame(&ctx, &mut shell, None);
    assert!(!shell.importing_model());
    assert!(shell.scene_objects().len() > before);
    assert_eq!(shell.history.undo_len(), steps + 1, "one undo step");
    assert!(shell.has_unsaved_changes());
    assert!(shell.notice.as_deref().unwrap().contains("two.glb"));
    assert!(shell.edit_error.is_none());

    shell.undo();
    assert_eq!(shell.scene_objects().len(), before);
}

#[test]
fn a_file_that_cannot_be_read_is_reported_and_the_scene_is_kept() {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let (mut shell, _, _) = two_cubes(DVec3::ONE);
    let before = shell.scene_objects();
    let steps = shell.history.undo_len();
    let ctx = context();
    let answer = reading(&mut shell, "/tmp/part.fbx");
    let refused = || ModelIoError::UnsupportedFormat(PathBuf::from("/tmp/part.fbx"));
    answer.send(Err(refused())).unwrap();
    frame(&ctx, &mut shell, None);
    assert!(!shell.importing_model());
    assert_eq!(shell.scene_objects(), before);
    assert_eq!(shell.history.undo_len(), steps);
    assert_eq!(
        shell.edit_error,
        Some(strings::import_failed(&refused().into()))
    );
    assert!(shell.edit_error.as_deref().unwrap().contains("part.fbx"));
}

#[test]
fn a_worker_that_dies_is_reported() {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let (mut shell, _, _) = two_cubes(DVec3::ONE);
    let before = shell.scene_objects();
    let ctx = context();
    drop(reading(&mut shell, "/tmp/lost.obj"));
    frame(&ctx, &mut shell, None);
    assert!(!shell.importing_model());
    assert_eq!(
        shell.edit_error.as_deref(),
        Some("Could not import: The background reading stopped without answering.")
    );
    assert_eq!(shell.scene_objects(), before);
}

#[test]
fn escape_cancels_and_a_late_answer_goes_nowhere() {
    let (mut shell, _, _) = two_cubes(DVec3::ONE);
    let before = shell.scene_objects();
    let dirty = shell.has_unsaved_changes();
    let steps = shell.history.undo_len();
    let ctx = context();
    let (model, path) = some_model("cancelled");
    let answer = reading(&mut shell, path.to_str().unwrap());
    frame(&ctx, &mut shell, None);
    frame(&ctx, &mut shell, Some(Key::Escape));
    assert!(!shell.importing_model());
    assert_eq!(shell.notice, Some(strings::importing_cancelled()));
    assert!(answer.send(Ok(model)).is_err(), "nobody listens any more");
    frame(&ctx, &mut shell, None);
    assert_eq!(shell.scene_objects(), before);
    assert_eq!(shell.history.undo_len(), steps);
    assert_eq!(shell.has_unsaved_changes(), dirty);
}

#[test]
fn the_scene_cannot_be_edited_while_the_model_is_read() {
    let (mut shell, _, _) = two_cubes(DVec3::ONE);
    shell.apply(EditRequest::Add {
        kind: space3d_core::NodeKind::Group,
        parent: None,
    });
    let steps = shell.history.undo_len();
    assert!(steps >= 1, "something to undo");
    let ctx = context();
    let _answer = reading(&mut shell, "/tmp/slow.glb");
    let mut input = RawInput::default();
    input.events.push(Event::Key {
        key: Key::Z,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    });
    let mut output = ctx.run_ui(input, |ui| shell.show(ui));
    output.textures_delta.clear();
    assert_eq!(shell.history.undo_len(), steps, "Ctrl+Z did nothing");
}

#[test]
fn the_window_texts_exist_in_both_languages() {
    for language in [space3d_i18n::Language::Fr, space3d_i18n::Language::En] {
        space3d_i18n::set_language(language);
        for text in [
            strings::importing_title(),
            strings::importing_progress("a.glb"),
            strings::importing_cancelled(),
        ] {
            assert!(!text.starts_with("import-run"), "raw key: {text}");
        }
        assert!(strings::importing_progress("a.glb").contains("a.glb"));
    }
    space3d_i18n::set_language(space3d_i18n::Language::En);
    assert_eq!(strings::importing_title(), "Importing");
    assert_eq!(
        strings::importing_cancelled(),
        "Import cancelled: the scene is unchanged."
    );
    space3d_i18n::set_language(space3d_i18n::Language::Fr);
    assert_eq!(strings::importing_title(), "Importation");
    assert_eq!(
        strings::importing_cancelled(),
        "Importation annulée : la scène n'a pas changé."
    );
    space3d_i18n::set_language(space3d_i18n::Language::En);
}
