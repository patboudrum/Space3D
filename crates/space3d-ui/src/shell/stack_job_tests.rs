//! Booleans of modifier stacks through the shell: computed on a worker while the previous result
//! stays on display, one undo step for the edit, obsolete workers dropped (ADR-0144).

use std::time::{Duration, Instant};

use glam::DVec3;
use space3d_core::{BooleanOp, BooleanParams, Modifier, ModifierKind, Scene, Transform};

use super::boolean_tests::{frame, two_cubes};
use super::*;

fn boolean_with(op: BooleanOp, tool: NodeId) -> Modifier {
    Modifier::new(ModifierKind::Boolean(BooleanParams {
        op,
        tool: tool.raw(),
    }))
}

/// Draws frames until no stack is out of date and no worker runs.
fn settle(shell: &mut Shell) {
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let deadline = Instant::now() + Duration::from_secs(30);
    while shell.stack_job_pending() {
        assert!(Instant::now() < deadline, "the stack never settled");
        frame(&ctx, shell, None);
        std::thread::sleep(Duration::from_millis(1));
    }
    // One more frame installs a result that arrived on the last poll.
    frame(&ctx, shell, None);
}

fn volume(shell: &Shell, id: NodeId) -> f64 {
    shell
        .scene()
        .node(id)
        .unwrap()
        .mesh()
        .unwrap()
        .signed_volume()
}

fn add_boolean(shell: &mut Shell, target: NodeId, op: BooleanOp, tool: NodeId) {
    shell.apply(EditRequest::SetModifiers {
        node: target,
        modifiers: vec![boolean_with(op, tool)],
    });
}

#[test]
fn the_edit_returns_at_once_and_the_worker_fills_the_result_in() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    let steps = shell.history.undo_len();
    add_boolean(&mut shell, a, BooleanOp::Difference, b);
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    // One undo step, and the cube is still whole: the scene did not compute anything.
    assert_eq!(shell.history.undo_len(), steps + 1);
    assert!((volume(&shell, a) - 8.0).abs() < 1e-9);
    assert!(shell.stack_job_pending());

    settle(&mut shell);
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert!((volume(&shell, a) - 7.0).abs() < 1e-9);
    // Installing the result is not an edit.
    assert_eq!(shell.history.undo_len(), steps + 1);
    assert!(!shell.stack_job_pending());

    shell.undo();
    assert!((volume(&shell, a) - 8.0).abs() < 1e-9);
    assert!(!shell.stack_job_pending());
    shell.redo();
    settle(&mut shell);
    assert!((volume(&shell, a) - 7.0).abs() < 1e-9);
}

#[test]
fn moving_the_tool_recomputes_the_result() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    add_boolean(&mut shell, a, BooleanOp::Difference, b);
    settle(&mut shell);
    let from = shell.scene().node(b).unwrap().transform;
    let to = Transform {
        translation: DVec3::new(10.0, 0.0, 0.0),
        ..from
    };
    shell.apply(EditRequest::Commit { node: b, from, to });
    // The old carving stays until the worker is done.
    assert!((volume(&shell, a) - 7.0).abs() < 1e-9);
    assert!(shell.stack_job_pending());
    settle(&mut shell);
    assert!((volume(&shell, a) - 8.0).abs() < 1e-9);
}

#[test]
fn an_obsolete_worker_is_dropped_and_the_new_state_wins() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    add_boolean(&mut shell, a, BooleanOp::Difference, b);
    // One frame starts the worker; the tool then moves before its result is read.
    frame(&ctx, &mut shell, None);
    assert!(shell.stack_run.is_some());
    let from = shell.scene().node(b).unwrap().transform;
    let to = Transform {
        translation: DVec3::new(10.0, 0.0, 0.0),
        ..from
    };
    shell.apply(EditRequest::Commit { node: b, from, to });
    settle(&mut shell);
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert!((volume(&shell, a) - 8.0).abs() < 1e-9);
}

#[test]
fn a_boolean_that_leaves_nothing_is_reported_in_the_selected_language() {
    for (language, expected) in [
        (
            space3d_i18n::Language::Fr,
            "Modificateur 1 sauté : Le résultat du booléen est vide",
        ),
        (
            space3d_i18n::Language::En,
            "Modifier 1 skipped: The boolean result is empty",
        ),
    ] {
        space3d_i18n::set_language(language);
        let (mut shell, a, b) = two_cubes(DVec3::ZERO);
        add_boolean(&mut shell, a, BooleanOp::Difference, b);
        settle(&mut shell);
        let shown = shell.edit_error.clone().unwrap_or_default();
        assert!(shown.contains(expected), "{language:?}: {shown}");
        assert!(!shown.contains("the result of the boolean"), "{shown}");
        assert!((volume(&shell, a) - 8.0).abs() < 1e-9);
        assert!(!shell.stack_job_pending());
    }
    space3d_i18n::set_language(space3d_i18n::Language::En);
}

#[test]
fn a_stack_that_leaves_nothing_keeps_the_volume_of_the_target() {
    let (mut shell, a, b) = two_cubes(DVec3::ZERO);
    add_boolean(&mut shell, a, BooleanOp::Difference, b);
    settle(&mut shell);
    assert!(shell.edit_error.is_some());
    assert!((volume(&shell, a) - 8.0).abs() < 1e-9);
    assert!(!shell.stack_job_pending());
}

#[test]
fn replacing_the_project_stops_the_worker() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    add_boolean(&mut shell, a, BooleanOp::Difference, b);
    frame(&ctx, &mut shell, None);
    assert!(shell.stack_run.is_some());
    shell.install(Scene::new(), None);
    assert!(shell.stack_run.is_none());
    assert!(
        shell.scene().deferred_booleans(),
        "the new scene is deferred too"
    );
    assert!(!shell.stack_job_pending());
}
