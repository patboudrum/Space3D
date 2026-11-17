//! Greebles through the shell: one undo step, selection kept, refusals reported.

use space3d_core::{NodeKind, PrimitiveKind, ScatterParams};

use super::*;

fn shell_with_cube() -> (Shell, NodeId) {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.apply(EditRequest::Add {
        kind: NodeKind::Mesh(PrimitiveKind::Cube),
        parent: None,
    });
    let id = shell.selection().unwrap();
    (shell, id)
}

fn face_count(shell: &Shell, id: NodeId) -> usize {
    shell
        .scene()
        .node(id)
        .unwrap()
        .base_mesh()
        .unwrap()
        .face_count()
}

fn params() -> ScatterParams {
    ScatterParams {
        density: 20.0,
        ..ScatterParams::default()
    }
}

#[test]
fn a_scatter_is_one_undo_step_that_keeps_the_face_selection() {
    let (mut shell, id) = shell_with_cube();
    let before = face_count(&shell, id);
    shell.apply(EditRequest::SelectFace(id, 2));
    let steps = shell.history.undo_len();

    shell.apply(EditRequest::Scatter {
        node: id,
        faces: vec![2],
        params: params(),
    });
    assert!(shell.edit_error.is_none());
    assert!(face_count(&shell, id) > before);
    assert_eq!(shell.history.undo_len(), steps + 1);
    assert_eq!(shell.faces, [2], "original face indices did not move");

    shell.undo();
    assert_eq!(face_count(&shell, id), before);
    shell.redo();
    assert!(face_count(&shell, id) > before);
}

#[test]
fn a_refused_scatter_is_reported_and_changes_nothing() {
    let (mut shell, id) = shell_with_cube();
    let before = face_count(&shell, id);
    let steps = shell.history.undo_len();
    let nan = ScatterParams {
        density: f64::NAN,
        ..params()
    };
    for (faces, params) in [(vec![99], params()), (vec![], nan)] {
        shell.edit_error = None;
        shell.apply(EditRequest::Scatter {
            node: id,
            faces: faces.clone(),
            params,
        });
        assert!(shell.edit_error.is_some(), "{faces:?} {params:?}");
        assert_eq!(face_count(&shell, id), before);
        assert_eq!(shell.history.undo_len(), steps);
    }
}

#[test]
fn a_scatter_on_several_faces_is_one_step_and_keeps_the_whole_selection() {
    let (mut shell, id) = shell_with_cube();
    shell.apply(EditRequest::SelectFace(id, 2));
    shell.apply(EditRequest::ToggleFace(id, 4));
    let before = face_count(&shell, id);
    let steps = shell.history.undo_len();
    shell.apply(EditRequest::Scatter {
        node: id,
        faces: shell.faces.clone(),
        params: params(),
    });
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert!(face_count(&shell, id) > before);
    assert_eq!(shell.history.undo_len(), steps + 1);
    assert_eq!(shell.faces, [2, 4]);
    shell.undo();
    assert_eq!(face_count(&shell, id), before);
}
