//! Booleans through the shell: one undo step, selection kept on the result, refusals reported.

use glam::DVec3;
use space3d_core::{BooleanOp, NodeKind, PrimitiveKind, Transform};

use super::*;

/// A shell whose scene is two cubes, the second one moved by `offset`; returns their ids.
fn two_cubes(offset: DVec3) -> (Shell, NodeId, NodeId) {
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

    shell.apply(EditRequest::Boolean {
        target: a,
        tool: b,
        op: BooleanOp::Difference,
    });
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
    // Two cubes at the same place: the difference is empty.
    let (mut shell, a, b) = two_cubes(DVec3::ZERO);
    let before = shell.scene_objects();
    let steps = shell.history.undo_len();
    shell.apply(EditRequest::Boolean {
        target: a,
        tool: b,
        op: BooleanOp::Difference,
    });
    assert!(shell.edit_error.is_some());
    assert_eq!(shell.scene_objects(), before);
    assert_eq!(shell.history.undo_len(), steps);
}
