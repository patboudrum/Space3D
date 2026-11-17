//! The live preview of a modifier stack: shown, never recorded, dropped on record / cancel / select.

use space3d_core::{ArrayParams, Modifier, ModifierKind};

use super::*;

fn setup() -> (Shell, NodeId) {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    // A new shell starts with a selected cube and a clean project.
    let shell = Shell::new(Layouts::default(), gpu);
    let id = shell.selection().unwrap();
    (shell, id)
}

fn array(count: u32) -> Vec<Modifier> {
    vec![Modifier::new(ModifierKind::Array(ArrayParams {
        count,
        ..ArrayParams::default()
    }))]
}

fn preview(id: NodeId, modifiers: Vec<Modifier>) -> EditRequest {
    EditRequest::PreviewModifiers {
        node: id,
        modifiers,
    }
}

fn faces_drawn(shell: &Shell) -> usize {
    shell.scene_objects()[0].mesh.face_count()
}

#[test]
fn a_previewed_stack_is_drawn_but_not_recorded() {
    let (mut shell, id) = setup();
    assert_eq!(faces_drawn(&shell), 6);
    shell.apply(preview(id, array(3)));
    assert_eq!(
        faces_drawn(&shell),
        18,
        "three copies of the cube are drawn"
    );
    assert!(shell.scene().node(id).unwrap().modifiers.is_empty());
    assert!(!shell.has_unsaved_changes());
    assert!(shell.edit_error.is_none());

    // A new value replaces the previous preview.
    shell.apply(preview(id, array(2)));
    assert_eq!(faces_drawn(&shell), 12);

    shell.apply(EditRequest::CancelPreview);
    assert_eq!(faces_drawn(&shell), 6);
    shell.undo(); // nothing was recorded
    assert_eq!(faces_drawn(&shell), 6);
}

#[test]
fn a_disabled_stack_previews_the_bare_mesh() {
    let (mut shell, id) = setup();
    shell.apply(EditRequest::SetModifiers {
        node: id,
        modifiers: array(3),
    });
    assert_eq!(faces_drawn(&shell), 18);
    let mut off = array(3);
    off[0].enabled = false;
    shell.apply(preview(id, off));
    assert_eq!(faces_drawn(&shell), 6, "the recorded stack is not used");
    shell.apply(EditRequest::CancelPreview);
    assert_eq!(faces_drawn(&shell), 18, "back to the recorded stack");
}

#[test]
fn recording_the_stack_drops_the_preview_and_makes_one_step() {
    let (mut shell, id) = setup();
    shell.apply(preview(id, array(3)));
    shell.apply(EditRequest::SetModifiers {
        node: id,
        modifiers: array(4),
    });
    assert!(shell.modifier_preview.is_none());
    assert_eq!(
        faces_drawn(&shell),
        24,
        "the recorded stack, not the preview"
    );
    assert!(shell.has_unsaved_changes());
    shell.undo();
    assert_eq!(faces_drawn(&shell), 6, "one undo undoes it");
}

#[test]
fn selecting_something_else_drops_the_preview() {
    let (mut shell, id) = setup();
    shell.apply(preview(id, array(3)));
    shell.apply(EditRequest::Select(None));
    assert_eq!(faces_drawn(&shell), 6);
    shell.apply(preview(id, array(3)));
    shell.apply(EditRequest::SelectFace(id, 0));
    assert_eq!(faces_drawn(&shell), 6);
}

#[test]
fn applying_bakes_the_stack_in_one_step_and_clears_the_preview_and_faces() {
    let (mut shell, id) = setup();
    shell.apply(EditRequest::SetModifiers {
        node: id,
        modifiers: array(3),
    });
    shell.apply(EditRequest::SelectFace(id, 2));
    assert!(!shell.faces.is_empty());
    shell.apply(preview(id, array(4)));
    assert_eq!(faces_drawn(&shell), 24);

    shell.apply(EditRequest::ApplyModifiers { node: id });
    assert!(shell.modifier_preview.is_none(), "no stale preview");
    assert!(shell.edit_error.is_none());
    assert_eq!(
        faces_drawn(&shell),
        18,
        "the recorded stack is what is baked"
    );
    let node = shell.scene().node(id).unwrap();
    assert!(node.modifiers.is_empty());
    assert_eq!(node.base_mesh().unwrap().face_count(), 18);
    assert!(shell.faces.is_empty(), "face indices changed");

    shell.undo();
    assert_eq!(faces_drawn(&shell), 18);
    let node = shell.scene().node(id).unwrap();
    assert_eq!(node.modifiers.len(), 1, "one undo restores the stack");
    assert_eq!(node.base_mesh().unwrap().face_count(), 6);
}

#[test]
fn applying_nothing_is_refused_without_a_trace() {
    let (mut shell, id) = setup();
    shell.apply(EditRequest::ApplyModifiers { node: id });
    assert!(shell.edit_error.is_some(), "the user is told");
    assert_eq!(faces_drawn(&shell), 6);
    assert!(!shell.has_unsaved_changes());
}
