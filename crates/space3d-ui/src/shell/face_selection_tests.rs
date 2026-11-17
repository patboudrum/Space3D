//! Selecting several faces through the shell, and editing them in one undo step.

use glam::{DMat4, DVec3};
use space3d_core::{MeshOp, NodeKind, PrimitiveKind, RegionMode};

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

fn face_facing(dir: DVec3) -> u32 {
    let cube = PrimitiveKind::Cube.mesh();
    cube.faces()
        .find(|&f| cube.face_normal(f).dot(dir) > 0.99)
        .unwrap()
        .index() as u32
}

/// The drawn object of node `id` (the shell starts with a cube of its own).
fn object(shell: &Shell, id: NodeId) -> crate::scene_objects::SceneObject {
    let objects = shell.scene_objects();
    objects.into_iter().find(|o| o.node == id).unwrap()
}

fn highlighted(shell: &Shell, id: NodeId) -> Vec<u32> {
    object(shell, id).faces.to_vec()
}

#[test]
fn toggling_adds_and_removes_faces_and_a_plain_selection_replaces_them() {
    let (mut shell, id) = shell_with_cube();
    shell.apply(EditRequest::SelectFace(id, 2));
    shell.apply(EditRequest::ToggleFace(id, 4));
    shell.apply(EditRequest::ToggleFace(id, 1));
    assert_eq!(shell.faces, [2, 4, 1], "the last one is the active face");
    assert_eq!(highlighted(&shell, id), [2, 4, 1]);

    shell.apply(EditRequest::ToggleFace(id, 4));
    assert_eq!(shell.faces, [2, 1], "a selected face is removed");
    shell.apply(EditRequest::SelectFace(id, 5));
    assert_eq!(shell.faces, [5], "a plain click replaces the selection");
    shell.apply(EditRequest::ToggleFace(id, 5));
    assert!(shell.faces.is_empty());
    assert_eq!(shell.selection(), Some(id), "the object stays selected");

    // Starting with Shift+click selects the object and that one face.
    shell.apply(EditRequest::Select(None));
    shell.apply(EditRequest::ToggleFace(id, 3));
    assert_eq!(
        (shell.selection(), shell.faces.clone()),
        (Some(id), vec![3])
    );
}

#[test]
fn toggling_a_face_of_another_object_starts_a_new_selection() {
    let (mut shell, first) = shell_with_cube();
    shell.apply(EditRequest::Add {
        kind: NodeKind::Mesh(PrimitiveKind::Cube),
        parent: None,
    });
    let second = shell.selection().unwrap();
    assert_ne!(first, second);
    shell.apply(EditRequest::SelectFace(first, 0));
    shell.apply(EditRequest::ToggleFace(first, 1));
    shell.apply(EditRequest::ToggleFace(second, 3));
    assert_eq!(
        (shell.selection(), shell.faces.clone()),
        (Some(second), vec![3]),
        "faces of the first object are dropped"
    );
}

#[test]
fn an_operator_on_several_faces_is_one_undo_step_and_keeps_them_selected() {
    let (mut shell, id) = shell_with_cube();
    let (top, front) = (face_facing(DVec3::Y), face_facing(DVec3::Z));
    shell.apply(EditRequest::SelectFace(id, top));
    shell.apply(EditRequest::ToggleFace(id, front));
    let before = object(&shell, id).clone();

    for (mode, count) in [(RegionMode::Region, 12), (RegionMode::Individual, 14)] {
        shell.apply(EditRequest::MeshOp {
            node: id,
            faces: vec![top, front],
            op: MeshOp::Extrude,
            amount: 0.3,
            mode,
            shape: space3d_core::BevelShape::default(),
        });
        assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
        let after = object(&shell, id).clone();
        assert_eq!(after.mesh.face_count(), count, "{mode:?}");
        assert_eq!(*after.faces, [top, front], "the moved faces stay selected");
        shell.undo();
        assert_eq!(object(&shell, id).mesh.id(), before.mesh.id());
    }
}

#[test]
fn a_gizmo_drag_on_several_faces_previews_then_commits_one_step() {
    let (mut shell, id) = shell_with_cube();
    let (top, front) = (face_facing(DVec3::Y), face_facing(DVec3::Z));
    shell.apply(EditRequest::SelectFace(id, top));
    shell.apply(EditRequest::ToggleFace(id, front));
    let before = object(&shell, id).clone();
    let up = DMat4::from_translation(DVec3::Y);

    shell.apply(EditRequest::PreviewFace {
        node: id,
        faces: vec![top, front],
        delta: up,
    });
    let live = object(&shell, id).clone();
    let (lo, hi) = live.mesh.bounds().unwrap();
    assert_eq!(
        (lo.y, hi.y),
        (-1.0, 2.0),
        "the shared edge moved once, not twice"
    );
    assert_eq!(*live.faces, [top, front]);
    assert!(
        shell.scene().node(id).unwrap().edited.is_none(),
        "a preview records nothing"
    );

    shell.apply(EditRequest::CommitFace {
        node: id,
        faces: vec![top, front],
        delta: up,
    });
    assert_eq!(object(&shell, id).mesh.bounds().unwrap().1.y, 2.0);
    shell.undo();
    assert_eq!(object(&shell, id), before, "one undo restores the cube");
}

#[test]
fn a_refused_operator_on_several_faces_leaves_no_trace() {
    let (mut shell, id) = shell_with_cube();
    let all: Vec<u32> = (0..6).collect();
    let before = shell.scene_objects();
    let unsaved = shell.has_unsaved_changes();
    shell.apply(EditRequest::MeshOp {
        node: id,
        faces: all,
        op: MeshOp::Bevel,
        amount: 0.1,
        mode: RegionMode::Region,
        shape: space3d_core::BevelShape::default(),
    });
    assert!(shell.edit_error.is_some(), "a closed region has no outline");
    assert_eq!(shell.scene_objects(), before);
    assert_eq!(shell.has_unsaved_changes(), unsaved);
}
