//! Booleans through the shell: computed on a worker, one undo step, selection kept on the result,
//! refusals reported, cancellation and stale results (ADR-0140).

use std::time::{Duration, Instant};

use egui::{Event, Key, Modifiers, RawInput};
use glam::DVec3;
use space3d_core::{BooleanOp, MeshError, NodeKind, PrimitiveKind, Transform};

use super::*;

/// Draws one frame (the shell polls the worker there), pressing `key` if given.
pub(super) fn frame(ctx: &egui::Context, shell: &mut Shell, key: Option<Key>) {
    let mut input = RawInput::default();
    if let Some(key) = key {
        input.events.push(Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
    }
    let mut output = ctx.run_ui(input, |ui| shell.show(ui));
    output.textures_delta.clear();
}

/// Draws frames until the worker has delivered its result and the shell has applied it.
pub(super) fn settle(shell: &mut Shell) {
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let deadline = Instant::now() + Duration::from_secs(30);
    while shell.boolean_running() {
        assert!(Instant::now() < deadline, "the boolean never finished");
        frame(&ctx, shell, None);
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Asks for `op` between two cubes and waits for the result.
fn run(shell: &mut Shell, target: NodeId, tool: NodeId, op: BooleanOp) {
    shell.apply(EditRequest::Boolean {
        target,
        tools: vec![tool],
        op,
        keep_tool: false,
    });
    settle(shell);
}

/// A shell whose scene is two cubes, the second one moved by `offset`; returns their ids.
pub(super) fn two_cubes(offset: DVec3) -> (Shell, NodeId, NodeId) {
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    let add = |shell: &mut Shell| {
        shell.apply(EditRequest::Add {
            kind: NodeKind::Mesh(PrimitiveKind::Cube),
            parent: None,
        });
        shell.selection().unwrap()
    };
    let (a, b) = (add(&mut shell), add(&mut shell));
    let from = shell.scene().node(b).unwrap().transform;
    let to = Transform {
        translation: from.translation + offset,
        ..from
    };
    shell.apply(EditRequest::Commit { node: b, from, to });
    (shell, a, b)
}

#[test]
fn a_boolean_is_one_undo_step_and_keeps_the_result_selected() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    let objects = shell.scene_objects().len();
    shell.apply(EditRequest::SelectFace(b, 0));

    run(&mut shell, a, b, BooleanOp::Difference);
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert!(shell.has_unsaved_changes());
    assert_eq!(
        shell.selection(),
        Some(a),
        "the deleted tool is not selected"
    );
    assert!(shell.faces.is_empty());
    assert_eq!(shell.scene_objects().len(), objects - 1);
    let volume = |shell: &Shell| {
        shell
            .scene()
            .node(a)
            .unwrap()
            .mesh()
            .unwrap()
            .signed_volume()
    };
    assert!((volume(&shell) - 7.0).abs() < 1e-9);

    shell.undo();
    assert_eq!(shell.scene_objects().len(), objects);
    assert!(shell.scene().contains(b));
    assert!((volume(&shell) - 8.0).abs() < 1e-9);
    shell.redo();
    assert!(!shell.scene().contains(b));
    assert!((volume(&shell) - 7.0).abs() < 1e-9);
}

#[test]
fn a_boolean_that_leaves_nothing_is_reported_and_changes_nothing() {
    // Two cubes at the same place: the difference is empty. The reason is shown in the language
    // of the user, not as the English message of the engine.
    for (language, expected) in [
        (
            space3d_i18n::Language::Fr,
            "Échec de la modification : Le résultat du booléen est vide",
        ),
        (
            space3d_i18n::Language::En,
            "Edit failed: The boolean result is empty",
        ),
    ] {
        space3d_i18n::set_language(language);
        let (mut shell, a, b) = two_cubes(DVec3::ZERO);
        run(&mut shell, a, b, BooleanOp::Difference);
        let shown = shell.edit_error.clone().unwrap_or_default();
        assert!(shown.starts_with(expected), "{language:?}: {shown}");
    }
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let (mut shell, a, b) = two_cubes(DVec3::ZERO);
    let before = shell.scene_objects();
    let steps = shell.history.undo_len();
    run(&mut shell, a, b, BooleanOp::Difference);
    assert!(shell.edit_error.is_some());
    assert_eq!(shell.scene_objects(), before);
    assert_eq!(shell.history.undo_len(), steps);
}

#[test]
fn the_scene_is_untouched_until_the_worker_is_polled() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    let before = shell.scene_objects();
    let steps = shell.history.undo_len();

    shell.apply(EditRequest::Boolean {
        target: a,
        tools: vec![b],
        op: BooleanOp::Union,
        keep_tool: false,
    });
    assert!(shell.boolean_running());
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert_eq!(
        shell.scene_objects(),
        before,
        "nothing changes at the request"
    );
    assert_eq!(shell.history.undo_len(), steps);

    settle(&mut shell);
    assert!(!shell.boolean_running());
    assert_eq!(shell.history.undo_len(), steps + 1);
    assert!(!shell.scene().contains(b));
}

/// Text painted by one frame, to tell whether a window is on screen.
fn painted_text(ctx: &egui::Context, shell: &mut Shell) -> String {
    let mut output = ctx.run_ui(RawInput::default(), |ui| shell.show(ui));
    output.textures_delta.clear();
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => Some(text.galley.text().to_string()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_progress_window_shows_while_it_runs_and_goes_when_it_is_done() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let message = strings::boolean_progress(0);
    let message = message.split('0').next().unwrap().to_string();
    assert!(
        !painted_text(&ctx, &mut shell).contains(&message),
        "no window at rest"
    );

    // The worker waits for the gate: the run is certainly in progress.
    let (open, gate) = std::sync::mpsc::channel::<()>();
    shell
        .start_boolean_with(a, vec![b], BooleanOp::Union, false, move |job, control| {
            let _ = gate.recv_timeout(Duration::from_secs(30));
            job.run(Some(control))
        })
        .unwrap();
    // A new window is laid out invisibly on its first frame.
    painted_text(&ctx, &mut shell);
    assert!(painted_text(&ctx, &mut shell).contains(&message));
    assert!(shell.boolean_running());

    open.send(()).unwrap();
    settle(&mut shell);
    assert!(
        !painted_text(&ctx, &mut shell).contains(&message),
        "the window is gone"
    );
    assert!(!shell.scene().contains(b));
}

#[test]
fn escape_cancels_the_boolean_reaches_the_worker_and_leaves_the_scene_alone() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    let before = shell.scene_objects();
    let steps = shell.history.undo_len();
    let dirty = shell.has_unsaved_changes();
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);

    // A worker that only ends when told to stop, and says so.
    let (stopped, heard) = std::sync::mpsc::channel::<()>();
    shell
        .start_boolean_with(
            a,
            vec![b],
            BooleanOp::Difference,
            false,
            move |_, control| {
                let deadline = Instant::now() + Duration::from_secs(30);
                while !control.is_cancelled() && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(1));
                }
                let _ = stopped.send(());
                Err(MeshError::Cancelled)
            },
        )
        .unwrap();
    frame(&ctx, &mut shell, None);
    assert!(shell.boolean_running(), "still working");

    frame(&ctx, &mut shell, Some(Key::Escape));
    assert!(!shell.boolean_running());
    assert!(
        heard.recv_timeout(Duration::from_secs(10)).is_ok(),
        "the worker was told to stop"
    );
    assert_eq!(shell.scene_objects(), before);
    assert_eq!(shell.history.undo_len(), steps);
    assert_eq!(shell.has_unsaved_changes(), dirty);
    assert_eq!(shell.notice, Some(strings::boolean_cancelled()));
    assert_eq!(shell.edit_error, None);
}

#[test]
fn a_worker_that_reports_cancelled_on_its_own_is_not_an_error() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    shell
        .start_boolean_with(a, vec![b], BooleanOp::Union, false, |_, _| {
            Err(MeshError::Cancelled)
        })
        .unwrap();
    settle(&mut shell);
    assert_eq!(shell.edit_error, None);
    assert_eq!(shell.notice, Some(strings::boolean_cancelled()));
    assert!(shell.scene().contains(b));
}

#[test]
fn a_worker_that_fails_or_dies_is_reported() {
    for dies in [false, true] {
        let (mut shell, a, b) = two_cubes(DVec3::ONE);
        let steps = shell.history.undo_len();
        shell
            .start_boolean_with(a, vec![b], BooleanOp::Union, false, move |_, _| {
                assert!(!dies, "the worker dies");
                Err(MeshError::TooLarge)
            })
            .unwrap();
        settle(&mut shell);
        assert!(shell.edit_error.is_some(), "dies = {dies}");
        assert_eq!(shell.history.undo_len(), steps);
        assert!(shell.scene().contains(b));
        assert!(!shell.boolean_running());
    }
}

#[test]
fn cancelling_a_run_drops_its_result() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    let steps = shell.history.undo_len();
    shell.apply(EditRequest::Boolean {
        target: a,
        tools: vec![b],
        op: BooleanOp::Union,
        keep_tool: false,
    });
    shell.cancel_boolean();
    assert!(!shell.boolean_running());
    // Whatever the worker still sends goes nowhere.
    std::thread::sleep(Duration::from_millis(50));
    settle(&mut shell);
    assert_eq!(shell.history.undo_len(), steps);
    assert!(shell.scene().contains(b));
}

#[test]
fn a_second_boolean_is_refused_while_one_runs() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    shell.apply(EditRequest::Boolean {
        target: a,
        tools: vec![b],
        op: BooleanOp::Union,
        keep_tool: false,
    });
    shell.apply(EditRequest::Boolean {
        target: a,
        tools: vec![b],
        op: BooleanOp::Intersection,
        keep_tool: false,
    });
    assert_eq!(
        shell.edit_error,
        Some(strings::edit_failed(&space3d_core::SceneError::MeshEdit(
            strings::boolean_busy()
        )))
    );
    assert!(shell.boolean_running(), "the first run goes on");
    settle(&mut shell);
    // The union was applied: 8 + 8 - overlap 1.
    let volume = shell
        .scene()
        .node(a)
        .unwrap()
        .mesh()
        .unwrap()
        .signed_volume();
    assert!((volume - 15.0).abs() < 1e-9, "{volume}");
}

#[test]
fn objects_changed_meanwhile_make_the_result_refused() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    shell.apply(EditRequest::Boolean {
        target: a,
        tools: vec![b],
        op: BooleanOp::Difference,
        keep_tool: false,
    });
    // The tool is moved while the worker computes.
    let from = shell.scene().node(b).unwrap().transform;
    let to = Transform {
        translation: from.translation + DVec3::new(9.0, 0.0, 0.0),
        ..from
    };
    shell.apply(EditRequest::Commit { node: b, from, to });
    let steps = shell.history.undo_len();
    settle(&mut shell);

    assert!(shell.edit_error.is_some(), "the refusal is reported");
    assert!(shell.scene().contains(b), "the tool is still there");
    assert_eq!(shell.history.undo_len(), steps, "nothing was recorded");
    let volume = shell
        .scene()
        .node(a)
        .unwrap()
        .mesh()
        .unwrap()
        .signed_volume();
    assert!((volume - 8.0).abs() < 1e-9);
}

#[test]
fn replacing_the_project_cancels_the_run() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    shell.apply(EditRequest::Boolean {
        target: a,
        tools: vec![b],
        op: BooleanOp::Union,
        keep_tool: false,
    });
    shell.project_loaded(space3d_core::Scene::new(), "other.s3d".into());
    assert!(!shell.boolean_running());
    assert!(shell.scene().node(a).is_none());
}

#[test]
fn the_texts_exist_in_both_languages() {
    for language in [space3d_i18n::Language::Fr, space3d_i18n::Language::En] {
        space3d_i18n::set_language(language);
        let progress = strings::boolean_progress(42);
        assert!(progress.contains("42"), "{language:?}: {progress}");
        for text in [
            strings::boolean_title(),
            strings::boolean_cancelled(),
            strings::boolean_busy(),
        ] {
            assert!(
                !text.is_empty() && !text.starts_with("boolean-run"),
                "{text}"
            );
        }
    }
    space3d_i18n::set_language(space3d_i18n::Language::Fr);
}

#[test]
fn a_kept_second_object_stays_untouched_and_undo_gives_back_the_target_only() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    let objects = shell.scene_objects().len();
    let tool_before = shell.scene().node(b).unwrap().clone();
    let volume = |shell: &Shell, id| {
        shell
            .scene()
            .node(id)
            .unwrap()
            .mesh()
            .unwrap()
            .signed_volume()
    };

    shell.apply(EditRequest::Boolean {
        target: a,
        tools: vec![b],
        op: BooleanOp::Difference,
        keep_tool: true,
    });
    settle(&mut shell);
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert_eq!(shell.selection(), Some(a));
    assert_eq!(shell.scene_objects().len(), objects, "nothing was deleted");
    assert_eq!(*shell.scene().node(b).unwrap(), tool_before);
    assert!((volume(&shell, a) - 7.0).abs() < 1e-9);
    assert!(shell.has_unsaved_changes());

    shell.undo();
    assert_eq!(shell.scene_objects().len(), objects);
    assert!((volume(&shell, a) - 8.0).abs() < 1e-9);
    assert_eq!(*shell.scene().node(b).unwrap(), tool_before);
    shell.redo();
    assert!((volume(&shell, a) - 7.0).abs() < 1e-9);
    assert_eq!(*shell.scene().node(b).unwrap(), tool_before);
}

#[test]
fn a_kept_second_object_may_have_children() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    shell.apply(EditRequest::Add {
        kind: NodeKind::Group,
        parent: Some(b),
    });
    let child = shell.selection().unwrap();
    assert!(shell.scene().contains(child));

    // Deleted, the tool would take the child with it: refused.
    run(&mut shell, a, b, BooleanOp::Union);
    assert!(shell.edit_error.is_some());
    assert!(shell.scene().contains(b) && shell.scene().contains(child));

    shell.apply(EditRequest::Boolean {
        target: a,
        tools: vec![b],
        op: BooleanOp::Union,
        keep_tool: true,
    });
    settle(&mut shell);
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert!(shell.scene().contains(b) && shell.scene().contains(child));
}
