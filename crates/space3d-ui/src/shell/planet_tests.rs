//! Planets through the shell: adding, live preview, one undo step per edit, what the viewport gets.

use space3d_core::{PlanetKind, PlanetParams};

use super::*;

fn shell() -> Shell {
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.apply(EditRequest::AddPlanet {
        kind: PlanetKind::Ice,
        parent: None,
    });
    shell
}

fn planet(shell: &Shell) -> PlanetParams {
    let id = shell.selection().expect("the new planet is selected");
    shell.scene().node(id).unwrap().planet.unwrap()
}

#[test]
fn adding_a_planet_selects_it_and_rests_it_on_the_ground_at_its_radius() {
    let shell = shell();
    let id = shell.selection().unwrap();
    let node = shell.scene().node(id).unwrap();
    assert_eq!(planet(&shell).kind, PlanetKind::Ice);
    assert_eq!(node.transform.scale, glam::DVec3::splat(1.5));
    assert_eq!(node.transform.translation.y, 1.5);
    let objects = shell.scene_objects();
    let drawn = objects.iter().find(|o| o.node == id).unwrap();
    assert_eq!(drawn.planet, node.planet, "the viewport gets the planet");
    assert!(shell.edit_error.is_none());
    assert!(shell.has_unsaved_changes());
}

#[test]
fn every_new_planet_gets_its_own_seed() {
    let mut shell = shell();
    let first = planet(&shell);
    shell.apply(EditRequest::AddPlanet {
        kind: PlanetKind::Ice,
        parent: None,
    });
    assert_ne!(planet(&shell).seed, first.seed);
}

#[test]
fn undoing_the_add_removes_the_planet() {
    let mut shell = shell();
    let id = shell.selection().unwrap();
    shell.undo();
    assert!(shell.scene().node(id).is_none());
    shell.redo();
    assert!(shell.scene().node(id).unwrap().planet.is_some());
}

#[test]
fn a_preview_is_drawn_but_not_recorded_and_recording_is_one_step() {
    let mut shell = shell();
    let id = shell.selection().unwrap();
    let stored = planet(&shell);
    let edited = PlanetParams {
        relief: 0.9,
        ..stored
    };
    let undo_before = shell.history.undo_len();
    shell.apply(EditRequest::PreviewPlanet(id, edited));
    let drawn = shell.scene_objects().into_iter().find(|o| o.node == id);
    assert_eq!(drawn.unwrap().planet, Some(edited));
    assert_eq!(planet(&shell), stored, "the scene is untouched");
    assert_eq!(shell.history.undo_len(), undo_before);

    shell.apply(EditRequest::SetPlanet(id, edited));
    assert!(shell.planet_preview.is_none());
    assert_eq!(planet(&shell), edited);
    assert_eq!(shell.history.undo_len(), undo_before + 1);
    shell.undo();
    assert_eq!(planet(&shell), stored);
}

#[test]
fn undo_drops_a_pending_preview() {
    let mut shell = shell();
    let id = shell.selection().unwrap();
    let stored = planet(&shell);
    shell.apply(EditRequest::SetPlanet(
        id,
        PlanetParams {
            scale: 4.0,
            ..stored
        },
    ));
    shell.apply(EditRequest::PreviewPlanet(
        id,
        PlanetParams {
            scale: 5.0,
            ..stored
        },
    ));
    shell.undo();
    let drawn = shell.scene_objects().into_iter().find(|o| o.node == id);
    assert_eq!(drawn.unwrap().planet, Some(stored));
}

#[test]
fn an_invalid_planet_is_reported_and_changes_nothing() {
    let mut shell = shell();
    let id = shell.selection().unwrap();
    let stored = planet(&shell);
    shell.apply(EditRequest::SetPlanet(
        id,
        PlanetParams {
            coverage: 3.0,
            ..stored
        },
    ));
    assert!(shell.edit_error.is_some());
    assert_eq!(planet(&shell), stored);
}

#[test]
fn a_planet_can_be_added_under_a_group_without_the_ground_offset() {
    let mut shell = shell();
    shell.apply(EditRequest::Add {
        kind: space3d_core::NodeKind::Group,
        parent: None,
    });
    let group = shell.selection();
    shell.apply(EditRequest::AddPlanet {
        kind: PlanetKind::Gas,
        parent: group,
    });
    let node = shell.scene().node(shell.selection().unwrap()).unwrap();
    assert_eq!(node.parent, group);
    assert_eq!(node.transform.translation.y, 0.0);
}
