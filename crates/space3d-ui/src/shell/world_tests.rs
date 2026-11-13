//! The world through the shell: live preview, one undo step per edit, what the viewport gets.

use space3d_core::WorldParams;

use super::*;

fn shell() -> Shell {
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    Shell::new(Layouts::default(), gpu)
}

fn nebula(amount: f32) -> WorldParams {
    WorldParams {
        nebula_amount: amount,
        ..WorldParams::default()
    }
}

#[test]
fn a_new_shell_shows_the_default_world() {
    assert_eq!(shell().world(), WorldParams::default());
}

#[test]
fn a_preview_is_shown_but_not_recorded() {
    let mut shell = shell();
    let undo_before = shell.history.undo_len();
    shell.apply(EditRequest::PreviewWorld(nebula(0.9)));
    assert_eq!(shell.world(), nebula(0.9));
    assert_eq!(*shell.scene().world(), WorldParams::default());
    assert_eq!(shell.history.undo_len(), undo_before);
}

#[test]
fn recording_is_one_undo_step_that_clears_the_preview() {
    let mut shell = shell();
    shell.apply(EditRequest::PreviewWorld(nebula(0.9)));
    shell.apply(EditRequest::SetWorld(nebula(0.9)));
    assert!(shell.world_preview.is_none());
    assert_eq!(*shell.scene().world(), nebula(0.9));
    assert!(shell.edit_error.is_none());
    shell.undo();
    assert_eq!(shell.world(), WorldParams::default());
    shell.redo();
    assert_eq!(shell.world(), nebula(0.9));
}

#[test]
fn undo_drops_a_pending_preview() {
    let mut shell = shell();
    shell.apply(EditRequest::SetWorld(nebula(0.2)));
    shell.apply(EditRequest::PreviewWorld(nebula(1.0)));
    shell.undo();
    assert_eq!(shell.world(), WorldParams::default());
}

#[test]
fn an_invalid_world_is_reported_and_changes_nothing() {
    let mut shell = shell();
    shell.apply(EditRequest::SetWorld(nebula(7.0)));
    assert!(shell.edit_error.is_some());
    assert_eq!(shell.world(), WorldParams::default());
}

#[test]
fn a_recorded_world_marks_the_project_as_changed() {
    let mut shell = shell();
    assert!(!shell.has_unsaved_changes());
    shell.apply(EditRequest::SetWorld(nebula(0.3)));
    assert!(shell.has_unsaved_changes());
}
