//! Boolean preview through the shell: shown without touching the scene, applied as computed,
//! dropped when it no longer matches (ADR-0142).

use glam::DVec3;
use space3d_core::{BooleanOp, Transform};

use super::boolean_tests::{settle, two_cubes};
use super::*;

/// Previews like the panel does: the target is the selected object.
fn preview(shell: &mut Shell, target: NodeId, tool: NodeId, op: BooleanOp, keep_tool: bool) {
    shell.apply(EditRequest::Select(Some(target)));
    shell.apply(EditRequest::PreviewBoolean {
        target,
        tools: vec![tool],
        op,
        keep_tool,
    });
    settle(shell);
}

fn apply(shell: &mut Shell, target: NodeId, tool: NodeId, op: BooleanOp, keep_tool: bool) {
    shell.apply(EditRequest::Boolean {
        target,
        tools: vec![tool],
        op,
        keep_tool,
    });
}

/// Volume of what the viewport draws for `node`.
fn shown_volume(shell: &Shell, node: NodeId) -> f64 {
    shell
        .scene_objects()
        .iter()
        .find(|o| o.node == node)
        .expect("drawn")
        .mesh
        .signed_volume()
}

/// What the shell does each frame before drawing: check the preview against the scene (the
/// panels are not drawn here: the properties panel would drop a preview it did not ask for).
fn tick(shell: &mut Shell) {
    shell.refresh_boolean_preview();
}

#[test]
fn a_preview_shows_the_result_and_leaves_the_scene_alone() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    let (steps, objects, dirty) = (
        shell.history.undo_len(),
        shell.scene_objects().len(),
        shell.has_unsaved_changes(),
    );
    assert!((shown_volume(&shell, a) - 8.0).abs() < 1e-9);

    preview(&mut shell, a, b, BooleanOp::Difference, false);
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert!(shell.notice.is_some(), "the status bar says what to do");
    assert!(shell.boolean_preview_key().is_some());

    // Drawn: the difference, without the second object.
    assert!((shown_volume(&shell, a) - 7.0).abs() < 1e-9);
    assert_eq!(shell.scene_objects().len(), objects - 1);
    // Recorded: nothing.
    assert!(shell.scene().contains(b));
    assert_eq!(shell.history.undo_len(), steps);
    assert_eq!(shell.has_unsaved_changes(), dirty);
    let real = shell
        .scene()
        .node(a)
        .unwrap()
        .mesh()
        .unwrap()
        .signed_volume();
    assert!((real - 8.0).abs() < 1e-9);
}

#[test]
fn a_kept_second_object_stays_drawn_in_the_preview() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    let objects = shell.scene_objects().len();
    preview(&mut shell, a, b, BooleanOp::Union, true);
    assert_eq!(shell.scene_objects().len(), objects);
    assert!(
        (shown_volume(&shell, b) - 8.0).abs() < 1e-9,
        "tool as it is"
    );
    assert!((shown_volume(&shell, a) - 15.0).abs() < 1e-9, "the union");
}

#[test]
fn applying_the_same_choice_records_the_previewed_mesh_without_a_new_run() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    preview(&mut shell, a, b, BooleanOp::Difference, false);
    let shown = shell
        .scene_objects()
        .iter()
        .find(|o| o.node == a)
        .unwrap()
        .mesh
        .id();
    let steps = shell.history.undo_len();

    apply(&mut shell, a, b, BooleanOp::Difference, false);
    assert!(!shell.boolean_running(), "no worker: the result is there");
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert_eq!(shell.history.undo_len(), steps + 1);
    assert!(!shell.scene().contains(b));
    assert_eq!(shell.selection(), Some(a));
    let recorded = shell.scene().node(a).unwrap().shared_mesh().unwrap().id();
    assert_eq!(recorded, shown, "the previewed mesh itself");
    assert!(shell.boolean_preview_key().is_none(), "consumed");

    shell.undo();
    assert!(shell.scene().contains(b));
    assert!((shown_volume(&shell, a) - 8.0).abs() < 1e-9);
}

#[test]
fn applying_another_choice_computes_it_and_drops_the_preview() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    preview(&mut shell, a, b, BooleanOp::Union, false);
    for (op, keep) in [(BooleanOp::Intersection, false), (BooleanOp::Union, true)] {
        preview(&mut shell, a, b, BooleanOp::Union, false);
        apply(&mut shell, a, b, op, keep);
        assert!(shell.boolean_running(), "{op:?} {keep}: computed afresh");
        assert!(shell.boolean_preview_key().is_none());
        shell.cancel_boolean();
        settle(&mut shell);
    }
    assert!(shell.scene().contains(b), "nothing was applied");
}

#[test]
fn cancelling_the_preview_shows_the_scene_again() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    shell.apply(EditRequest::Select(Some(a)));
    let before = shell.scene_objects();
    preview(&mut shell, a, b, BooleanOp::Union, false);
    assert!(
        shell.scene_objects() != before,
        "the preview shows something else"
    );
    shell.apply(EditRequest::CancelBooleanPreview);
    assert!(shell.boolean_preview_key().is_none());
    assert!(shell.scene_objects() == before);
}

#[test]
fn a_preview_does_not_survive_a_change_of_the_objects() {
    // The tool is moved, an unrelated edit does not matter, the target is edited.
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    preview(&mut shell, a, b, BooleanOp::Difference, false);
    tick(&mut shell);
    assert!(shell.boolean_preview_key().is_some(), "still valid");

    let from = shell.scene().node(b).unwrap().transform;
    let to = Transform::from_translation(from.translation + DVec3::X);
    shell.apply(EditRequest::Commit { node: b, from, to });
    tick(&mut shell);
    assert!(shell.boolean_preview_key().is_none(), "the tool moved");
    assert_eq!(shell.notice, Some(strings::boolean_preview_stale()));
    assert!((shown_volume(&shell, a) - 8.0).abs() < 1e-9);
    assert!(shell.scene().contains(b));
}

#[test]
fn a_preview_does_not_survive_undo_or_another_selection() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    preview(&mut shell, a, b, BooleanOp::Difference, false);
    shell.apply(EditRequest::Select(Some(b)));
    tick(&mut shell);
    assert!(
        shell.boolean_preview_key().is_none(),
        "another object selected"
    );

    shell.apply(EditRequest::Select(Some(a)));
    preview(&mut shell, a, b, BooleanOp::Difference, false);
    shell.undo(); // undoes the move of the tool
    tick(&mut shell);
    assert!(shell.boolean_preview_key().is_none(), "the tool is back");
    assert!((shown_volume(&shell, a) - 8.0).abs() < 1e-9);
}

#[test]
fn a_preview_of_an_empty_result_is_reported_and_shows_nothing() {
    let (mut shell, a, b) = two_cubes(DVec3::ZERO);
    shell.apply(EditRequest::Select(Some(a)));
    let before = shell.scene_objects();
    preview(&mut shell, a, b, BooleanOp::Difference, false);
    assert!(shell.edit_error.is_some());
    assert!(shell.boolean_preview_key().is_none());
    assert!(shell.scene_objects() == before);
}

#[test]
fn a_preview_waits_for_the_running_boolean() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    shell.apply(EditRequest::PreviewBoolean {
        target: a,
        tools: vec![b],
        op: BooleanOp::Union,
        keep_tool: false,
    });
    shell.apply(EditRequest::PreviewBoolean {
        target: a,
        tools: vec![b],
        op: BooleanOp::Union,
        keep_tool: false,
    });
    assert!(shell.edit_error.is_some(), "one boolean at a time");
    settle(&mut shell);
}

#[test]
fn replacing_the_project_drops_the_preview() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    preview(&mut shell, a, b, BooleanOp::Union, false);
    shell.install(space3d_core::Scene::default(), None);
    assert!(shell.boolean_preview_key().is_none());
}

#[test]
fn the_preview_does_not_paint_the_faces_of_the_mesh_it_replaces() {
    let (mut shell, a, b) = two_cubes(DVec3::ONE);
    shell.apply(EditRequest::AddMaterial(vec![
        space3d_core::MaterialTarget::face(a, 0),
    ]));
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    let painted = |shell: &Shell| {
        shell
            .scene_objects()
            .iter()
            .find(|o| o.node == a)
            .unwrap()
            .face_materials
            .is_some()
    };
    assert!(painted(&shell), "the cube has a painted face");

    preview(&mut shell, a, b, BooleanOp::Union, false);
    assert!(!painted(&shell), "the faces of the result are new");
    shell.apply(EditRequest::CancelBooleanPreview);
    assert!(painted(&shell));
}
