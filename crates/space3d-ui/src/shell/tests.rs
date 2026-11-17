//! Shell-level tests: edits go through commands and Ctrl+Z / Ctrl+Y drive undo / redo.

use egui::{Event, Key, Modifiers, RawInput};
use space3d_core::{NodeKind, PrimitiveKind, RegionMode};

use super::*;

fn shell() -> (egui::Context, Shell) {
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    (ctx, Shell::new(Layouts::default(), gpu))
}

/// Runs one frame, optionally with a key press.
fn frame(ctx: &egui::Context, shell: &mut Shell, key: Option<(Key, Modifiers)>) {
    let mut input = RawInput::default();
    if let Some((key, modifiers)) = key {
        input.events.push(Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
    }
    let mut output = ctx.run_ui(input, |ui| shell.show(ui));
    output.textures_delta.clear();
}

fn ctrl() -> Modifiers {
    Modifiers {
        ctrl: true,
        command: true,
        ..Modifiers::default()
    }
}

fn add_cube(shell: &mut Shell) {
    shell.apply(EditRequest::Add {
        kind: NodeKind::Mesh(PrimitiveKind::Cube),
        parent: None,
    });
}

#[test]
fn starts_with_one_cube_and_nothing_to_undo() {
    let (_, mut shell) = shell();
    assert_eq!(shell.scene().len(), 1);
    assert!(shell.selection.is_some());
    shell.undo();
    assert_eq!(shell.scene().len(), 1, "the initial scene is not an edit");
}

#[test]
fn ctrl_z_and_ctrl_y_undo_and_redo() {
    let (ctx, mut shell) = shell();
    add_cube(&mut shell);
    assert_eq!(shell.scene().len(), 2);

    frame(&ctx, &mut shell, Some((Key::Z, ctrl())));
    assert_eq!(shell.scene().len(), 1, "Ctrl+Z undoes the add");
    assert!(shell.selection.is_none_or(|id| shell.scene().contains(id)));

    frame(&ctx, &mut shell, Some((Key::Y, ctrl())));
    assert_eq!(shell.scene().len(), 2, "Ctrl+Y redoes it");

    frame(&ctx, &mut shell, Some((Key::Z, ctrl())));
    assert_eq!(shell.scene().len(), 1);
    let shift_ctrl = Modifiers {
        shift: true,
        ..ctrl()
    };
    frame(&ctx, &mut shell, Some((Key::Z, shift_ctrl)));
    assert_eq!(shell.scene().len(), 2, "Ctrl+Shift+Z also redoes");
}

#[test]
fn delete_rename_and_move_are_undoable() {
    let (_, mut shell) = shell();
    let first = shell.selection.unwrap();
    shell.apply(EditRequest::Rename(first, "Hull".into()));
    assert_eq!(shell.scene().node(first).unwrap().name, "Hull");
    add_cube(&mut shell);
    let child = shell.selection.unwrap();
    shell.apply(EditRequest::Add {
        kind: NodeKind::Group,
        parent: Some(child),
    });
    shell.apply(EditRequest::MoveToRoot(shell.selection.unwrap()));
    shell.apply(EditRequest::Remove(child));
    assert!(!shell.scene().contains(child));
    assert!(shell.selection.is_none_or(|id| shell.scene().contains(id)));

    for _ in 0..5 {
        shell.undo();
    }
    assert_eq!(shell.scene().len(), 1);
    assert_eq!(shell.scene().node(first).unwrap().name, "Cube");
    for _ in 0..5 {
        shell.redo();
    }
    assert_eq!(shell.scene().len(), 2);
    assert_eq!(shell.scene().node(first).unwrap().name, "Hull");
}

#[test]
fn failed_edit_is_reported_not_swallowed() {
    let (_, mut shell) = shell();
    let ghost = shell.scene.allocate_id();
    shell.apply(EditRequest::Remove(ghost));
    assert!(shell.edit_error.is_some());
    assert_eq!(shell.history.undo_len(), 0);
    add_cube(&mut shell);
    assert!(
        shell.edit_error.is_none(),
        "a successful edit clears the message"
    );
}

#[test]
fn every_primitive_is_added_selected_and_resting_on_the_ground() {
    let (_, mut shell) = shell();
    for primitive in PrimitiveKind::ALL {
        shell.apply(EditRequest::Add {
            kind: NodeKind::Mesh(primitive),
            parent: None,
        });
        let id = shell.selection().expect("the new node is selected");
        let node = shell.scene().node(id).unwrap();
        assert_eq!(node.kind, NodeKind::Mesh(primitive));
        let (lowest, _) = primitive.mesh().bounds().expect("primitives are not empty");
        let bottom = node.transform.translation.y + lowest.y;
        assert!(bottom.abs() < 1e-9, "{primitive:?} floats at {bottom}");
    }
    assert_eq!(shell.scene_objects().len(), 1 + PrimitiveKind::ALL.len());
    for _ in PrimitiveKind::ALL {
        shell.undo();
    }
    assert_eq!(shell.scene().len(), 1, "each add is one undo step");
}

#[test]
fn a_child_primitive_starts_at_its_parents_origin() {
    let (_, mut shell) = shell();
    let parent = shell.selection().unwrap();
    shell.apply(EditRequest::Add {
        kind: NodeKind::Mesh(PrimitiveKind::Sphere),
        parent: Some(parent),
    });
    let child = shell.selection().unwrap();
    let transform = shell.scene().node(child).unwrap().transform;
    assert_eq!(transform, space3d_core::Transform::IDENTITY);
}

#[test]
fn a_gizmo_drag_previews_live_and_commits_a_single_undo_step() {
    let (_, mut shell) = shell();
    let id = shell.selection().unwrap();
    let original = shell.scene().node(id).unwrap().transform;
    let moved = space3d_core::Transform::from_translation(glam::DVec3::new(5.0, 1.0, 0.0));

    shell.apply(EditRequest::Preview(id, moved));
    let live = shell.scene_objects()[0].world.w_axis.x;
    assert_eq!(live, 5.0, "the viewport shows the preview");
    assert_eq!(shell.scene().node(id).unwrap().transform, original);
    shell.undo(); // nothing recorded yet
    assert_eq!(shell.scene().len(), 1);

    shell.apply(EditRequest::Preview(id, moved));
    shell.apply(EditRequest::Commit {
        node: id,
        from: original,
        to: moved,
    });
    assert_eq!(shell.scene().node(id).unwrap().transform, moved);
    assert!(shell.has_unsaved_changes());
    shell.undo();
    assert_eq!(shell.scene().node(id).unwrap().transform, original);
    shell.redo();
    assert_eq!(shell.scene().node(id).unwrap().transform, moved);
    assert_eq!(shell.scene_objects()[0].world.w_axis.x, 5.0);
}

#[test]
fn cancelled_preview_leaves_no_trace() {
    let (_, mut shell) = shell();
    let id = shell.selection().unwrap();
    let before = shell.scene_objects();
    shell.apply(EditRequest::Preview(
        id,
        space3d_core::Transform::from_translation(glam::DVec3::splat(9.0)),
    ));
    shell.apply(EditRequest::CancelPreview);
    assert_eq!(shell.scene_objects(), before);
    assert!(!shell.has_unsaved_changes());
}

#[test]
fn face_selection_follows_the_node_and_dies_with_it() {
    let (_, mut shell) = shell();
    let id = shell.selection().unwrap();
    shell.apply(EditRequest::SelectFace(id, 2));
    assert_eq!(*shell.scene_objects()[0].faces, [2]);
    shell.apply(EditRequest::Select(Some(id)));
    assert_eq!(
        *shell.scene_objects()[0].faces,
        [] as [u32; 0],
        "plain selection drops the face"
    );
    shell.apply(EditRequest::SelectFace(id, 2));
    shell.apply(EditRequest::Remove(id));
    assert!(shell.selection().is_none());
    shell.undo();
    assert_eq!(
        *shell.scene_objects()[0].faces,
        [] as [u32; 0],
        "no stale face after undo"
    );
}

/// Index of the +Y face of the cube.
fn top_face() -> u32 {
    let cube = PrimitiveKind::Cube.mesh();
    cube.faces()
        .find(|&f| cube.face_normal(f).dot(glam::DVec3::Y) > 0.99)
        .unwrap()
        .index() as u32
}

#[test]
fn a_mesh_operator_is_one_undo_step_and_gets_a_new_gpu_identity() {
    use space3d_core::MeshOp;
    let (_, mut shell) = shell();
    let id = shell.selection().unwrap();
    let top = top_face();
    shell.apply(EditRequest::SelectFace(id, top));
    let before = shell.scene_objects()[0].clone();

    shell.apply(EditRequest::MeshOp {
        node: id,
        faces: vec![top],
        op: MeshOp::Extrude,
        amount: 0.5,
        mode: RegionMode::Region,
        shape: space3d_core::BevelShape::default(),
    });
    assert!(shell.edit_error.is_none());
    assert!(shell.has_unsaved_changes());
    let after = shell.scene_objects()[0].clone();
    assert_ne!(
        after.mesh.id(),
        before.mesh.id(),
        "a new mesh needs new GPU buffers"
    );
    assert_eq!(after.mesh.face_count(), 10);
    assert_eq!(*after.faces, [top], "the moved face stays selected");

    shell.undo();
    let undone = shell.scene_objects()[0].clone();
    assert_eq!(
        undone.mesh.id(),
        before.mesh.id(),
        "undo finds the old GPU buffers again"
    );
    shell.redo();
    assert_eq!(shell.scene_objects()[0].mesh.id(), after.mesh.id());
}

#[test]
fn a_refused_mesh_operator_reports_and_changes_nothing() {
    use space3d_core::MeshOp;
    let (_, mut shell) = shell();
    let id = shell.selection().unwrap();
    let before = shell.scene_objects();
    shell.apply(EditRequest::MeshOp {
        node: id,
        faces: vec![top_face()],
        op: MeshOp::Inset,
        amount: 50.0,
        mode: RegionMode::Region,
        shape: space3d_core::BevelShape::default(),
    });
    assert!(shell.edit_error.is_some(), "the user is told why");
    assert_eq!(shell.scene_objects(), before);
    assert!(!shell.has_unsaved_changes());
    shell.undo(); // nothing was recorded: must not undo the initial state or panic
    assert_eq!(shell.scene_objects(), before);
}

#[test]
fn a_face_drag_previews_live_and_commits_a_single_undo_step() {
    let (_, mut shell) = shell();
    let id = shell.selection().unwrap();
    let top = top_face();
    shell.apply(EditRequest::SelectFace(id, top));
    let before = shell.scene_objects()[0].clone();
    let up = glam::DMat4::from_translation(glam::DVec3::new(0.0, 0.5, 0.0));

    shell.apply(EditRequest::PreviewFace {
        node: id,
        faces: vec![top],
        delta: up,
    });
    let live = shell.scene_objects()[0].clone();
    let (_, hi) = live.mesh.bounds().unwrap();
    assert!(
        (hi.y - 1.5).abs() < 1e-12,
        "the viewport shows the moved face"
    );
    assert_eq!(*live.faces, [top]);
    assert!(
        shell.scene().node(id).unwrap().edited.is_none(),
        "scene untouched"
    );
    assert!(!shell.has_unsaved_changes());
    shell.apply(EditRequest::CancelPreview);
    assert_eq!(shell.scene_objects(), vec![before.clone()]);

    shell.apply(EditRequest::PreviewFace {
        node: id,
        faces: vec![top],
        delta: up,
    });
    shell.apply(EditRequest::CommitFace {
        node: id,
        faces: vec![top],
        delta: up,
    });
    let moved = shell.scene_objects()[0].clone();
    assert_eq!(moved.mesh.bounds().unwrap().1.y, 1.5);
    assert!(shell.has_unsaved_changes());
    assert_eq!(
        *shell.scene_objects()[0].faces,
        [top],
        "the face stays selected"
    );
    shell.undo();
    assert_eq!(shell.scene_objects()[0].mesh.id(), before.mesh.id());
    shell.redo();
    assert_eq!(shell.scene_objects()[0].mesh.id(), moved.mesh.id());
}

#[test]
fn a_non_finite_face_move_is_refused_without_trace() {
    let (_, mut shell) = shell();
    let id = shell.selection().unwrap();
    let before = shell.scene_objects();
    shell.apply(EditRequest::CommitFace {
        node: id,
        faces: vec![top_face()],
        delta: glam::DMat4::from_translation(glam::DVec3::splat(f64::NAN)),
    });
    assert!(shell.edit_error.is_some());
    assert_eq!(shell.scene_objects(), before);
    assert!(!shell.has_unsaved_changes());
}

fn array_of(count: u32) -> Vec<space3d_core::Modifier> {
    use space3d_core::{ArrayParams, Modifier, ModifierKind};
    vec![Modifier::new(ModifierKind::Array(ArrayParams {
        count,
        ..ArrayParams::default()
    }))]
}

#[test]
fn modifiers_are_one_undo_step_and_the_drawn_mesh_follows() {
    let (_, mut shell) = shell();
    let id = shell.selection().unwrap();
    let before = shell.scene_objects()[0].clone();
    assert!(!shell.has_unsaved_changes());

    shell.apply(EditRequest::SetModifiers {
        node: id,
        modifiers: array_of(3),
    });
    assert!(shell.edit_error.is_none());
    assert!(shell.has_unsaved_changes());
    let after = shell.scene_objects()[0].clone();
    assert_eq!(after.mesh.face_count(), 18);
    assert_ne!(after.mesh.id(), before.mesh.id(), "new GPU buffers");

    shell.undo();
    let undone = shell.scene_objects()[0].clone();
    assert_eq!(undone.mesh.id(), before.mesh.id(), "same buffers again");
    shell.redo();
    assert_eq!(shell.scene_objects()[0].mesh.face_count(), 18);
}

#[test]
fn modifiers_that_cannot_apply_are_reported_and_change_nothing() {
    let (_, mut shell) = shell();
    let id = shell.selection().unwrap();
    let before = shell.scene_objects();
    shell.apply(EditRequest::SetModifiers {
        node: id,
        modifiers: array_of(0),
    });
    assert!(shell.edit_error.is_some());
    assert_eq!(shell.scene_objects(), before);
    assert!(!shell.has_unsaved_changes());
}

#[test]
fn the_selected_face_is_highlighted_on_the_original_and_the_gizmo_edits_the_base() {
    let (_, mut shell) = shell();
    let id = shell.selection().unwrap();
    let top = top_face();
    shell.apply(EditRequest::SetModifiers {
        node: id,
        modifiers: array_of(3),
    });
    shell.apply(EditRequest::SelectFace(id, top));
    assert_eq!(*shell.scene_objects()[0].faces, [top], "first instance");

    // Dragging the face up by one: the live preview shows the stack on the moved base mesh.
    let up = glam::DMat4::from_translation(glam::DVec3::Y);
    shell.apply(EditRequest::PreviewFace {
        node: id,
        faces: vec![top],
        delta: up,
    });
    let live = shell.scene_objects()[0].clone();
    assert_eq!(live.mesh.face_count(), 18);
    assert_eq!(*live.faces, [top]);
    assert_eq!(live.mesh.bounds().unwrap().1.y, 2.0);

    shell.apply(EditRequest::CommitFace {
        node: id,
        faces: vec![top],
        delta: up,
    });
    let node = shell.scene().node(id).unwrap();
    assert_eq!(node.base_mesh().unwrap().bounds().unwrap().1.y, 2.0);
    let shown = &shell.scene_objects()[0];
    assert_eq!(shown.mesh.face_count(), 18);
    assert_eq!(shown.mesh.bounds().unwrap().1.x, 5.0, "three copies");
    assert_eq!(shown.mesh.bounds().unwrap().1.y, 2.0, "every copy follows");
    shell.undo();
    assert_eq!(shell.scene_objects()[0].mesh.bounds().unwrap().1.y, 1.0);
}
