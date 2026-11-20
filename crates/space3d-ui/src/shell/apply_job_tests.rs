//! "Apply" of a modifier stack through the shell: a stack with an enabled boolean is baked on a
//! worker (one undo step, cancellable, refused if the objects changed meanwhile), any other stack
//! at once (ADR-0146).

use std::time::{Duration, Instant};

use egui::Key;
use glam::DVec3;
use space3d_core::{
    BooleanOp, BooleanParams, MeshError, Modifier, ModifierKind, SceneError, Transform,
};

use super::boolean_tests::{frame, two_cubes};
use super::*;

fn boolean_with(tool: NodeId) -> Modifier {
    Modifier::new(ModifierKind::Boolean(BooleanParams {
        op: BooleanOp::Difference,
        tool: tool.raw(),
    }))
}

/// Draws frames until no stack is out of date, no worker runs and no bake is under way.
fn settle(shell: &mut Shell) {
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let deadline = Instant::now() + Duration::from_secs(30);
    while shell.stack_job_pending() || shell.apply_running() {
        assert!(Instant::now() < deadline, "the shell never settled");
        frame(&ctx, shell, None);
        std::thread::sleep(Duration::from_millis(1));
    }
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

/// Two cubes, the first one carved by the second, computed and up to date.
fn carved() -> (Shell, NodeId, NodeId) {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    shell.apply(EditRequest::SetModifiers {
        node: a,
        modifiers: vec![boolean_with(b)],
    });
    settle(&mut shell);
    assert!((volume(&shell, a) - 7.0).abs() < 1e-9);
    (shell, a, b)
}

#[test]
fn applying_a_stack_with_a_boolean_returns_at_once_and_bakes_it_on_a_worker() {
    let (mut shell, a, b) = carved();
    shell.apply(EditRequest::SelectFace(a, 2));
    let steps = shell.history.undo_len();

    shell.apply(EditRequest::ApplyModifiers { node: a });
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    // Nothing happened to the scene yet: a worker is on it.
    assert!(shell.apply_running());
    assert_eq!(shell.history.undo_len(), steps);
    assert_eq!(shell.scene().node(a).unwrap().modifiers.len(), 1);

    settle(&mut shell);
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert!(shell.scene().node(a).unwrap().modifiers.is_empty());
    assert!((volume(&shell, a) - 7.0).abs() < 1e-9);
    assert_eq!(shell.history.undo_len(), steps + 1, "one undo step");
    assert!(shell.faces.is_empty(), "the faces of the old mesh are gone");
    assert!(shell.scene().contains(b), "the tool stays");

    shell.undo();
    assert_eq!(shell.scene().node(a).unwrap().modifiers.len(), 1);
    assert!((volume(&shell, a) - 7.0).abs() < 1e-9);
    shell.redo();
    assert!(shell.scene().node(a).unwrap().modifiers.is_empty());
}

#[test]
fn a_stack_without_a_boolean_is_baked_at_once() {
    let (mut shell, a, _) = two_cubes(DVec3::ONE);
    let mirror = Modifier::new(ModifierKind::Mirror(Default::default()));
    shell.apply(EditRequest::SetModifiers {
        node: a,
        modifiers: vec![mirror],
    });
    shell.apply(EditRequest::ApplyModifiers { node: a });
    assert!(!shell.apply_running(), "no worker for a cheap bake");
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert!(shell.scene().node(a).unwrap().modifiers.is_empty());
}

#[test]
fn a_boolean_still_waiting_for_its_worker_is_not_baked_out_of_date() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    shell.apply(EditRequest::SetModifiers {
        node: a,
        modifiers: vec![boolean_with(b)],
    });
    let steps = shell.history.undo_len();
    shell.apply(EditRequest::ApplyModifiers { node: a });
    assert!(!shell.apply_running());
    assert_eq!(
        shell.edit_error,
        Some(strings::scene_edit_failed(&SceneError::Boolean(
            space3d_core::BooleanRefusal::Waiting
        )))
    );
    assert_eq!(shell.history.undo_len(), steps);
    // Once the result is there it can be baked.
    settle(&mut shell);
    shell.apply(EditRequest::ApplyModifiers { node: a });
    assert!(shell.apply_running());
    settle(&mut shell);
    assert!((volume(&shell, a) - 7.0).abs() < 1e-9);
    assert!(shell.scene().node(a).unwrap().modifiers.is_empty());
}

#[test]
fn escape_stops_the_bake_and_leaves_the_scene_alone() {
    let (mut shell, a, _) = carved();
    let (steps, dirty) = (shell.history.undo_len(), shell.has_unsaved_changes());
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);

    let (stopped, heard) = std::sync::mpsc::channel::<()>();
    shell
        .start_apply_with(a, move |_, control| {
            let deadline = Instant::now() + Duration::from_secs(30);
            while !control.is_cancelled() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(1));
            }
            let _ = stopped.send(());
            Err(MeshError::Cancelled)
        })
        .unwrap();
    frame(&ctx, &mut shell, None);
    assert!(shell.apply_running(), "still working");

    frame(&ctx, &mut shell, Some(Key::Escape));
    assert!(!shell.apply_running());
    assert!(heard.recv_timeout(Duration::from_secs(10)).is_ok());
    assert_eq!(shell.history.undo_len(), steps);
    assert_eq!(shell.has_unsaved_changes(), dirty);
    assert_eq!(shell.scene().node(a).unwrap().modifiers.len(), 1);
    assert_eq!(shell.notice, Some(strings::apply_cancelled()));
    assert_eq!(shell.edit_error, None);
}

#[test]
fn a_tool_moved_during_the_bake_refuses_the_result() {
    let (mut shell, a, b) = carved();
    let (release, wait) = std::sync::mpsc::channel::<()>();
    shell
        .start_apply_with(a, move |job, _| {
            let _ = wait.recv_timeout(Duration::from_secs(30));
            job.run(None)
        })
        .unwrap();
    let steps = shell.history.undo_len();
    let from = shell.scene().node(b).unwrap().transform;
    let to = Transform {
        translation: DVec3::new(10.0, 0.0, 0.0),
        ..from
    };
    shell.apply(EditRequest::Commit { node: b, from, to });
    let _ = release.send(());
    let deadline = Instant::now() + Duration::from_secs(30);
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    while shell.apply_running() {
        assert!(Instant::now() < deadline);
        frame(&ctx, &mut shell, None);
        std::thread::sleep(Duration::from_millis(1));
    }
    // Refused, with the reason, and the stack is still there.
    assert!(shell.edit_error.is_some());
    assert_eq!(shell.history.undo_len(), steps + 1, "only the move");
    assert_eq!(shell.scene().node(a).unwrap().modifiers.len(), 1);
}

#[test]
fn a_second_bake_or_boolean_is_refused_while_one_runs() {
    let (mut shell, a, b) = carved();
    let (release, wait) = std::sync::mpsc::channel::<()>();
    shell
        .start_apply_with(a, move |job, _| {
            let _ = wait.recv_timeout(Duration::from_secs(30));
            job.run(None)
        })
        .unwrap();
    shell.apply(EditRequest::ApplyModifiers { node: a });
    assert_eq!(
        shell.edit_error,
        Some(strings::scene_edit_failed(&SceneError::Boolean(
            space3d_core::BooleanRefusal::Busy
        )))
    );
    assert!(shell.apply_running(), "the first one goes on");
    let _ = release.send(());
    let _ = b;
    shell.cancel_apply();
}

#[test]
fn replacing_the_project_stops_the_bake() {
    let (mut shell, a, _) = carved();
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    shell.apply(EditRequest::ApplyModifiers { node: a });
    assert!(shell.apply_running());
    shell.install(Scene::new(), None);
    assert!(!shell.apply_running());
}
