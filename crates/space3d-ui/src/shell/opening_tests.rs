//! Opening a project off the interface thread (ADR-0146): a modal window while the worker
//! reads, the scene installed when it arrives, errors reported, cancellation, no editing meanwhile.

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use egui::{Event, Key, Modifiers, RawInput};
use glam::DVec3;
use space3d_core::{
    BooleanOp, BooleanParams, Modifier, ModifierKind, Scene, scene_from_json_deferred,
    scene_to_json,
};

use space3d_io::ProjectIoError;

use super::boolean_tests::{frame, two_cubes};
use super::*;

type Answer = Sender<Result<Scene, ProjectIoError>>;

/// A shell reading `name` for which the worker answers through the returned sender.
fn reading(shell: &mut Shell, name: &str) -> Answer {
    let (sender, receiver) = mpsc::channel();
    shell.project_loading(PathBuf::from(name), receiver);
    sender
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    ctx
}

/// A project file text: two cubes, the first one carved by the second.
fn carved_text() -> (String, NodeId) {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    let boolean = Modifier::new(ModifierKind::Boolean(BooleanParams {
        op: BooleanOp::Difference,
        tool: b.raw(),
    }));
    shell.apply(EditRequest::SetModifiers {
        node: a,
        modifiers: vec![boolean],
    });
    (scene_to_json(shell.scene()).unwrap(), a)
}

#[test]
fn the_scene_changes_only_when_the_worker_answers() {
    let (mut shell, _, _) = two_cubes(DVec3::ONE);
    let before = shell.scene_objects();
    let ctx = context();
    let answer = reading(&mut shell, "/tmp/other.s3d");
    assert!(shell.opening_project());

    frame(&ctx, &mut shell, None);
    frame(&ctx, &mut shell, None);
    assert!(shell.opening_project(), "still reading");
    assert_eq!(shell.scene_objects(), before);

    answer.send(Ok(Scene::new())).unwrap();
    frame(&ctx, &mut shell, None);
    assert!(!shell.opening_project());
    assert!(shell.scene_objects().is_empty());
    assert_eq!(shell.files.path, Some(PathBuf::from("/tmp/other.s3d")));
    assert!(!shell.has_unsaved_changes());
    assert_eq!(shell.history.undo_len(), 0);
    assert!(shell.scene().deferred_booleans());
}

#[test]
fn a_file_that_cannot_be_read_is_reported_and_the_project_is_kept() {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let (mut shell, _, _) = two_cubes(DVec3::ONE);
    let before = shell.scene_objects();
    let ctx = context();
    let answer = reading(&mut shell, "/tmp/broken.s3d");
    let refused = || ProjectIoError::Project {
        path: PathBuf::from("/tmp/broken.s3d"),
        source: space3d_core::ProjectError::NotAProject,
    };
    answer.send(Err(refused())).unwrap();
    frame(&ctx, &mut shell, None);
    assert!(!shell.opening_project());
    assert_eq!(shell.scene_objects(), before);
    assert_eq!(
        shell.edit_error.as_deref(),
        Some("Could not open: /tmp/broken.s3d: This file is not a Space3D project.")
    );
    assert_eq!(
        shell.edit_error,
        Some(strings::open_failed(&refused().into()))
    );
}

#[test]
fn a_worker_that_dies_is_reported() {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let (mut shell, _, _) = two_cubes(DVec3::ONE);
    let before = shell.scene_objects();
    let ctx = context();
    drop(reading(&mut shell, "/tmp/lost.s3d"));
    frame(&ctx, &mut shell, None);
    assert!(!shell.opening_project());
    assert_eq!(
        shell.edit_error.as_deref(),
        Some("Could not open: The background reading stopped without answering.")
    );
    assert_eq!(shell.scene_objects(), before);
}

#[test]
fn escape_cancels_and_a_late_answer_goes_nowhere() {
    let (mut shell, _, _) = two_cubes(DVec3::ONE);
    let before = shell.scene_objects();
    let (steps, dirty) = (shell.history.undo_len(), shell.has_unsaved_changes());
    let ctx = context();
    let answer = reading(&mut shell, "/tmp/slow.s3d");
    frame(&ctx, &mut shell, None);
    frame(&ctx, &mut shell, Some(Key::Escape));
    assert!(!shell.opening_project());
    assert_eq!(shell.notice, Some(strings::opening_cancelled()));
    assert!(
        answer.send(Ok(Scene::new())).is_err(),
        "nobody listens any more"
    );
    frame(&ctx, &mut shell, None);
    assert_eq!(shell.scene_objects(), before);
    assert_eq!(shell.history.undo_len(), steps);
    assert_eq!(shell.has_unsaved_changes(), dirty);
    assert_eq!(shell.files.path, None);
}

#[test]
fn the_project_cannot_be_edited_while_it_is_read() {
    let (mut shell, _, _) = two_cubes(DVec3::ONE);
    let steps = shell.history.undo_len();
    let ctx = context();
    let _answer = reading(&mut shell, "/tmp/slow.s3d");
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
fn a_boolean_of_the_opened_project_is_computed_by_the_stack_workers() {
    let (text, a) = carved_text();
    let scene = scene_from_json_deferred(&text).unwrap();
    let (mut shell, _, _) = two_cubes(DVec3::ONE);
    let ctx = context();
    reading(&mut shell, "/tmp/carved.s3d")
        .send(Ok(scene))
        .unwrap();
    frame(&ctx, &mut shell, None);
    assert!(!shell.opening_project());
    // Shown whole at first, carved once the worker is done: the interface never waited for it.
    let volume = |shell: &Shell| {
        shell
            .scene()
            .node(a)
            .unwrap()
            .mesh()
            .unwrap()
            .signed_volume()
    };
    assert!((volume(&shell) - 8.0).abs() < 1e-9);
    assert!(shell.stack_job_pending());
    let deadline = Instant::now() + Duration::from_secs(30);
    while shell.stack_job_pending() {
        assert!(Instant::now() < deadline, "the stack never settled");
        frame(&ctx, &mut shell, None);
        std::thread::sleep(Duration::from_millis(1));
    }
    frame(&ctx, &mut shell, None);
    assert!((volume(&shell) - 7.0).abs() < 1e-9);
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
}
