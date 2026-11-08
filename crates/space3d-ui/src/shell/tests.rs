//! Shell-level tests: edits go through commands and Ctrl+Z / Ctrl+Y drive undo / redo.

use egui::{Event, Key, Modifiers, RawInput};
use space3d_core::NodeKind;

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
        kind: NodeKind::Cube,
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
