//! A boolean with several tools through the shell: one worker, one undo step, a preview that
//! covers every tool (ADR-0148).

use glam::DVec3;
use space3d_core::{BooleanOp, NodeKind, PrimitiveKind, Transform};

use super::boolean_tests::{settle, two_cubes};
use super::*;

/// Three cubes of side 2 (volume 8): `a` at the origin, `b` and `c` each overlapping one of its
/// corners on a unit cube (volume 1), on opposite sides.
fn three_cubes() -> (Shell, NodeId, NodeId, NodeId) {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    shell.apply(EditRequest::Add {
        kind: NodeKind::Mesh(PrimitiveKind::Cube),
        parent: None,
    });
    let c = shell.selection().unwrap();
    let from = shell.scene().node(c).unwrap().transform;
    let to = Transform {
        translation: from.translation - DVec3::ONE,
        ..from
    };
    shell.apply(EditRequest::Commit { node: c, from, to });
    (shell, a, b, c)
}

fn volume(shell: &Shell, node: NodeId) -> f64 {
    shell
        .scene()
        .node(node)
        .unwrap()
        .mesh()
        .unwrap()
        .signed_volume()
}

fn shown_volume(shell: &Shell, node: NodeId) -> f64 {
    let objects = shell.scene_objects();
    objects
        .iter()
        .find(|o| o.node == node)
        .expect("drawn")
        .mesh
        .signed_volume()
}

fn request(target: NodeId, tools: &[NodeId], keep_tool: bool) -> (EditRequest, EditRequest) {
    let (op, tools) = (BooleanOp::Difference, tools.to_vec());
    (
        EditRequest::Boolean {
            target,
            tools: tools.clone(),
            op,
            keep_tool,
        },
        EditRequest::PreviewBoolean {
            target,
            tools,
            op,
            keep_tool,
        },
    )
}

#[test]
fn one_worker_removes_every_tool_in_a_single_undo_step() {
    let (mut shell, a, b, c) = three_cubes();
    let steps = shell.history.undo_len();
    shell.apply(request(a, &[b, c], false).0);
    assert!(shell.boolean_running());
    settle(&mut shell);
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert!((volume(&shell, a) - 6.0).abs() < 1e-9, "8 - 1 - 1");
    assert!(!shell.scene().contains(b) && !shell.scene().contains(c));
    assert_eq!(shell.selection(), Some(a));
    assert_eq!(shell.history.undo_len(), steps + 1);

    shell.undo();
    assert!(shell.scene().contains(b) && shell.scene().contains(c));
    assert!((volume(&shell, a) - 8.0).abs() < 1e-9);
    shell.redo();
    assert!((volume(&shell, a) - 6.0).abs() < 1e-9);
}

#[test]
fn a_second_tool_that_cannot_be_used_refuses_the_whole_request() {
    let (mut shell, a, b, c) = three_cubes();
    let steps = shell.history.undo_len();
    // The same tool twice, and the target among the tools: nothing starts.
    for tools in [vec![b, b], vec![b, a], vec![]] {
        shell.apply(request(a, &tools, false).0);
        assert!(!shell.boolean_running(), "{tools:?}");
        assert!(shell.edit_error.is_some(), "{tools:?}");
    }
    assert_eq!(shell.history.undo_len(), steps);
    assert!(shell.scene().contains(b) && shell.scene().contains(c));
}

#[test]
fn the_preview_shows_the_chain_without_any_tool_and_apply_reuses_it() {
    let (mut shell, a, b, c) = three_cubes();
    let (steps, objects) = (shell.history.undo_len(), shell.scene_objects().len());
    shell.apply(EditRequest::Select(Some(a)));
    shell.apply(request(a, &[b, c], false).1);
    settle(&mut shell);
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert!((shown_volume(&shell, a) - 6.0).abs() < 1e-9);
    assert_eq!(
        shell.scene_objects().len(),
        objects - 2,
        "both tools hidden"
    );
    assert_eq!(shell.boolean_preview_key().unwrap().1, vec![b, c]);
    assert_eq!(shell.history.undo_len(), steps, "nothing recorded");
    assert!((volume(&shell, a) - 8.0).abs() < 1e-9, "scene untouched");
    let shown = shell
        .scene_objects()
        .iter()
        .find(|o| o.node == a)
        .unwrap()
        .mesh
        .id();

    shell.apply(request(a, &[b, c], false).0);
    assert!(!shell.boolean_running(), "the preview is applied as it is");
    assert_eq!(shell.history.undo_len(), steps + 1);
    assert_eq!(
        shell.scene().node(a).unwrap().shared_mesh().unwrap().id(),
        shown
    );
    assert!(!shell.scene().contains(b) && !shell.scene().contains(c));
}

#[test]
fn kept_tools_stay_drawn_in_the_preview() {
    let (mut shell, a, b, c) = three_cubes();
    let objects = shell.scene_objects().len();
    shell.apply(EditRequest::Select(Some(a)));
    shell.apply(request(a, &[b, c], true).1);
    settle(&mut shell);
    assert_eq!(shell.scene_objects().len(), objects);
    assert!((shown_volume(&shell, a) - 6.0).abs() < 1e-9);
    assert!((shown_volume(&shell, b) - 8.0).abs() < 1e-9, "as it is");
}

#[test]
fn a_preview_of_other_tools_is_not_applied_and_a_moved_tool_drops_it() {
    let (mut shell, a, b, c) = three_cubes();
    shell.apply(EditRequest::Select(Some(a)));
    shell.apply(request(a, &[b, c], false).1);
    settle(&mut shell);

    // Only one of the two tools: another choice, computed afresh.
    shell.apply(request(a, &[b], false).0);
    assert!(shell.boolean_running());
    assert!(shell.boolean_preview_key().is_none());
    shell.cancel_boolean();
    settle(&mut shell);

    // Moving the *second* tool drops a preview of the pair.
    shell.apply(EditRequest::Select(Some(a)));
    shell.apply(request(a, &[b, c], false).1);
    settle(&mut shell);
    assert!(shell.boolean_preview_key().is_some());
    let from = shell.scene().node(c).unwrap().transform;
    let to = Transform {
        translation: from.translation + DVec3::new(0.0, 0.0, 5.0),
        ..from
    };
    shell.apply(EditRequest::Commit { node: c, from, to });
    shell.refresh_boolean_preview();
    assert!(shell.boolean_preview_key().is_none(), "stale");
}
