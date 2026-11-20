//! The live preview of a stack with a boolean (ADR-0145): the drawing never computes the
//! boolean, a worker does, the previous picture stays until its result arrives, nothing is
//! recorded, and everything is dropped when the preview ends.

use std::time::{Duration, Instant};

use glam::DVec3;
use space3d_core::{BooleanOp, BooleanParams, Modifier, ModifierKind};

use super::boolean_tests::{frame, two_cubes};
use super::*;

fn boolean_with(op: BooleanOp, tool: NodeId) -> Modifier {
    Modifier::new(ModifierKind::Boolean(BooleanParams {
        op,
        tool: tool.raw(),
    }))
}

fn preview(node: NodeId, op: BooleanOp, tool: NodeId) -> EditRequest {
    EditRequest::PreviewModifiers {
        node,
        modifiers: vec![boolean_with(op, tool)],
    }
}

fn drawn_volume(shell: &Shell, node: NodeId) -> f64 {
    let objects = shell.scene_objects();
    objects
        .iter()
        .find(|o| o.node == node)
        .unwrap()
        .mesh
        .signed_volume()
}

/// Draws frames until the preview of `node` shows `volume`.
fn wait_for(shell: &mut Shell, node: NodeId, volume: f64) {
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let deadline = Instant::now() + Duration::from_secs(30);
    while (drawn_volume(shell, node) - volume).abs() > 1e-9 {
        assert!(
            Instant::now() < deadline,
            "the preview never showed {volume}"
        );
        frame(&ctx, shell, None);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn the_boolean_is_left_out_until_the_worker_delivers() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    let steps = shell.history.undo_len();
    shell.apply(preview(a, BooleanOp::Difference, b));
    // The drawing returned at once with the cube whole; no worker has started yet.
    assert!((drawn_volume(&shell, a) - 8.0).abs() < 1e-9);
    assert!(shell.live_run.is_none());
    wait_for(&mut shell, a, 7.0);
    // Nothing was recorded.
    assert!(shell.scene().node(a).unwrap().modifiers.is_empty());
    assert!(
        (shell
            .scene()
            .node(a)
            .unwrap()
            .mesh()
            .unwrap()
            .signed_volume()
            - 8.0)
            .abs()
            < 1e-9
    );
    assert_eq!(shell.history.undo_len(), steps);
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
}

#[test]
fn a_new_value_replaces_the_picture_and_the_old_one_stays_meanwhile() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    shell.apply(preview(a, BooleanOp::Difference, b));
    wait_for(&mut shell, a, 7.0);
    shell.apply(preview(a, BooleanOp::Intersection, b));
    // Until the new result arrives the previous carving stays on display.
    assert!((drawn_volume(&shell, a) - 7.0).abs() < 1e-9);
    wait_for(&mut shell, a, 1.0);
}

#[test]
fn a_stack_without_boolean_is_still_drawn_at_once() {
    let (mut shell, a, _) = two_cubes(DVec3::ONE);
    let array = Modifier::new(ModifierKind::Array(space3d_core::ArrayParams {
        count: 2,
        ..Default::default()
    }));
    shell.apply(EditRequest::PreviewModifiers {
        node: a,
        modifiers: vec![array],
    });
    assert!((drawn_volume(&shell, a) - 16.0).abs() < 1e-9);
    assert!(shell.live_run.is_none());
}

#[test]
fn ending_the_preview_stops_the_worker_and_forgets_the_result() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    shell.apply(preview(a, BooleanOp::Difference, b));
    drawn_volume(&shell, a);
    assert!(shell.live_stacks.wanted().is_some());
    frame(&ctx, &mut shell, None);
    assert!(shell.live_run.is_some());
    shell.apply(EditRequest::CancelPreview);
    frame(&ctx, &mut shell, None);
    assert!(shell.live_run.is_none());
    assert!(shell.live_stacks.wanted().is_none());
    // A later preview starts from the recorded cube, not from the old result.
    shell.apply(preview(a, BooleanOp::Difference, b));
    assert!((drawn_volume(&shell, a) - 8.0).abs() < 1e-9);
}

#[test]
fn recording_the_stack_hands_over_to_the_scene_worker() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    shell.apply(preview(a, BooleanOp::Difference, b));
    wait_for(&mut shell, a, 7.0);
    shell.apply(EditRequest::SetModifiers {
        node: a,
        modifiers: vec![boolean_with(BooleanOp::Difference, b)],
    });
    wait_for(&mut shell, a, 7.0);
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let deadline = Instant::now() + Duration::from_secs(30);
    while shell.stack_job_pending() {
        assert!(Instant::now() < deadline, "the stack never settled");
        frame(&ctx, &mut shell, None);
        std::thread::sleep(Duration::from_millis(1));
    }
    frame(&ctx, &mut shell, None);
    assert!(shell.live_run.is_none());
    let recorded = shell
        .scene()
        .node(a)
        .unwrap()
        .mesh()
        .unwrap()
        .signed_volume();
    assert!((recorded - 7.0).abs() < 1e-9);
}

fn drawn_mesh_id(shell: &Shell, node: NodeId) -> u64 {
    let objects = shell.scene_objects();
    objects.iter().find(|o| o.node == node).unwrap().mesh.id()
}

fn record(shell: &mut Shell, node: NodeId, op: BooleanOp, tool: NodeId) {
    shell.apply(EditRequest::SetModifiers {
        node,
        modifiers: vec![boolean_with(op, tool)],
    });
}

#[test]
fn recording_reuses_the_result_the_preview_delivered() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    shell.apply(preview(a, BooleanOp::Difference, b));
    wait_for(&mut shell, a, 7.0);
    let computed = drawn_mesh_id(&shell, a);
    record(&mut shell, a, BooleanOp::Difference, b);
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    frame(&ctx, &mut shell, None);
    // No worker for the recorded stack: the scene holds the very mesh the preview computed.
    assert!(shell.stack_run.is_none());
    assert!(!shell.stack_job_pending());
    let recorded = shell.scene().node(a).unwrap().mesh().unwrap().clone();
    assert!((recorded.signed_volume() - 7.0).abs() < 1e-9);
    assert_eq!(drawn_mesh_id(&shell, a), computed);
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
}

#[test]
fn recording_takes_over_a_preview_still_running() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    shell.apply(preview(a, BooleanOp::Difference, b));
    drawn_volume(&shell, a);
    frame(&ctx, &mut shell, None);
    let control = shell.live_run.as_ref().unwrap().control.clone();
    record(&mut shell, a, BooleanOp::Difference, b);
    frame(&ctx, &mut shell, None);
    // The worker went on as the recorded stack's own: not cancelled, not replaced.
    assert!(shell.live_run.is_none());
    assert!(!control.is_cancelled());
    assert!(shell.stack_run.is_some());
    wait_for(&mut shell, a, 7.0);
    let deadline = Instant::now() + Duration::from_secs(30);
    while shell.stack_job_pending() {
        assert!(Instant::now() < deadline, "the stack never settled");
        frame(&ctx, &mut shell, None);
        std::thread::sleep(Duration::from_millis(1));
    }
    let recorded = shell.scene().node(a).unwrap().mesh().unwrap().clone();
    assert!((recorded.signed_volume() - 7.0).abs() < 1e-9);
}

#[test]
fn recording_another_stack_is_computed_again() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    shell.apply(preview(a, BooleanOp::Difference, b));
    wait_for(&mut shell, a, 7.0);
    // The user recorded something else than what was previewed.
    record(&mut shell, a, BooleanOp::Intersection, b);
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    frame(&ctx, &mut shell, None);
    assert!(shell.stack_run.is_some(), "a worker computes the new stack");
    let deadline = Instant::now() + Duration::from_secs(30);
    while shell.stack_job_pending() {
        assert!(Instant::now() < deadline, "the stack never settled");
        frame(&ctx, &mut shell, None);
        std::thread::sleep(Duration::from_millis(1));
    }
    let recorded = shell.scene().node(a).unwrap().mesh().unwrap().clone();
    assert!((recorded.signed_volume() - 1.0).abs() < 1e-9);
}

#[test]
fn a_kept_result_is_forgotten_when_the_project_is_replaced() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    shell.apply(preview(a, BooleanOp::Difference, b));
    wait_for(&mut shell, a, 7.0);
    let job = shell.scene.preview_stack_job(
        a,
        shell.scene().node(a).unwrap().base_shared_mesh().unwrap(),
        &[boolean_with(BooleanOp::Difference, b)],
    );
    shell.apply(EditRequest::CancelPreview);
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    frame(&ctx, &mut shell, None);
    // The preview ended; its result is kept for the recording only.
    assert!(shell.live_stacks.reusable(&job).is_some());
    shell.cancel_live_stacks();
    assert!(shell.live_stacks.reusable(&job).is_none());
}

#[test]
fn an_empty_preview_result_is_computed_again_to_report_why() {
    // The tool covers the target: the difference is empty, the modifier is skipped.
    let (mut shell, a, b) = two_cubes(DVec3::ZERO);
    shell.apply(preview(a, BooleanOp::Difference, b));
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let job = shell.scene.preview_stack_job(
        a,
        shell.scene().node(a).unwrap().base_shared_mesh().unwrap(),
        &[boolean_with(BooleanOp::Difference, b)],
    );
    let deadline = Instant::now() + Duration::from_secs(30);
    while shell.live_stacks.reusable(&job).is_none() {
        assert!(Instant::now() < deadline, "the preview never finished");
        drawn_volume(&shell, a);
        frame(&ctx, &mut shell, None);
        std::thread::sleep(Duration::from_millis(1));
    }
    record(&mut shell, a, BooleanOp::Difference, b);
    frame(&ctx, &mut shell, None);
    // Reusing it would lose the reason: a worker runs and the message is shown.
    assert!(shell.stack_run.is_some());
    let deadline = Instant::now() + Duration::from_secs(30);
    while shell.stack_job_pending() {
        assert!(Instant::now() < deadline, "the stack never settled");
        frame(&ctx, &mut shell, None);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(shell.edit_error.is_some());
}

#[test]
fn a_preview_still_running_for_something_else_is_stopped_at_recording() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    shell.apply(preview(a, BooleanOp::Difference, b));
    drawn_volume(&shell, a);
    frame(&ctx, &mut shell, None);
    let control = shell.live_run.as_ref().unwrap().control.clone();
    record(&mut shell, a, BooleanOp::Intersection, b);
    frame(&ctx, &mut shell, None);
    assert!(control.is_cancelled(), "its result would be the wrong one");
    wait_for(&mut shell, a, 1.0);
}
