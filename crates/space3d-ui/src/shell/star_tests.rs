//! Stars through the shell: adding, live preview, one undo step per edit, what the viewport gets.

use space3d_core::{StarKind, StarParams};

use super::*;

fn shell() -> Shell {
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.apply(EditRequest::AddStar {
        kind: StarKind::BlueGiant,
        parent: None,
    });
    shell
}

fn star(shell: &Shell) -> StarParams {
    let id = shell.selection().expect("the new star is selected");
    shell.scene().node(id).unwrap().star.unwrap()
}

#[test]
fn adding_a_star_selects_it_and_rests_it_on_the_ground_at_its_radius() {
    let shell = shell();
    let id = shell.selection().unwrap();
    let node = shell.scene().node(id).unwrap();
    let new = star(&shell);
    assert_eq!(
        (new.temperature, new.ghosts),
        (
            StarParams::new(StarKind::BlueGiant, 0).temperature,
            StarParams::new(StarKind::BlueGiant, 0).ghosts
        )
    );
    assert_eq!(node.transform.scale, glam::DVec3::splat(2.0));
    assert_eq!(node.transform.translation.y, 2.0);
    let objects = shell.scene_objects();
    let drawn = objects.iter().find(|o| o.node == id).unwrap();
    assert_eq!(drawn.star, node.star, "the viewport gets the star");
    assert!(drawn.planet.is_none());
    assert!(shell.edit_error.is_none() && shell.has_unsaved_changes());
}

#[test]
fn every_new_star_gets_its_own_seed_and_undo_removes_it() {
    let mut shell = shell();
    let (id, first) = (shell.selection().unwrap(), star(&shell));
    shell.apply(EditRequest::AddStar {
        kind: StarKind::BlueGiant,
        parent: None,
    });
    assert_ne!(star(&shell).seed, first.seed);
    shell.undo();
    shell.undo();
    assert!(shell.scene().node(id).is_none());
    shell.redo();
    assert!(shell.scene().node(id).unwrap().star.is_some());
}

#[test]
fn a_preview_is_drawn_but_not_recorded_and_recording_is_one_step() {
    let mut shell = shell();
    let id = shell.selection().unwrap();
    let stored = star(&shell);
    let edited = StarParams {
        flare: 0.1,
        ..stored
    };
    let undo_before = shell.history.undo_len();
    shell.apply(EditRequest::PreviewStar(id, edited));
    let drawn = shell.scene_objects().into_iter().find(|o| o.node == id);
    assert_eq!(drawn.unwrap().star, Some(edited));
    assert_eq!(star(&shell), stored, "the scene is untouched");
    assert_eq!(shell.history.undo_len(), undo_before);

    shell.apply(EditRequest::SetStar(id, edited));
    assert!(shell.star_preview.is_none());
    assert_eq!(star(&shell), edited);
    assert_eq!(shell.history.undo_len(), undo_before + 1);
    shell.undo();
    assert_eq!(star(&shell), stored);
}

#[test]
fn undo_drops_a_pending_preview() {
    let mut shell = shell();
    let id = shell.selection().unwrap();
    let stored = star(&shell);
    shell.apply(EditRequest::SetStar(
        id,
        StarParams {
            ghosts: 2,
            ..stored
        },
    ));
    shell.apply(EditRequest::PreviewStar(
        id,
        StarParams {
            ghosts: 8,
            ..stored
        },
    ));
    shell.undo();
    let drawn = shell.scene_objects().into_iter().find(|o| o.node == id);
    assert_eq!(drawn.unwrap().star, Some(stored));
}

#[test]
fn an_invalid_star_is_reported_and_changes_nothing() {
    let mut shell = shell();
    let id = shell.selection().unwrap();
    let stored = star(&shell);
    shell.apply(EditRequest::SetStar(
        id,
        StarParams {
            temperature: 5.0,
            ..stored
        },
    ));
    assert!(shell.edit_error.is_some());
    assert_eq!(star(&shell), stored);
}

#[test]
fn a_star_can_be_added_under_a_group_without_the_ground_offset() {
    let mut shell = shell();
    shell.apply(EditRequest::Add {
        kind: space3d_core::NodeKind::Group,
        parent: None,
    });
    let group = shell.selection();
    shell.apply(EditRequest::AddStar {
        kind: StarKind::Sun,
        parent: group,
    });
    let node = shell.scene().node(shell.selection().unwrap()).unwrap();
    assert_eq!(node.parent, group);
    assert_eq!(node.transform.translation.y, 0.0);
}
