//! The gizmo for screen readers (E9.6m): its nodes in the accessibility tree and the sentence
//! said after a keyboard step.

use super::*;
use crate::strings;
use egui::accesskit::{Live, Node, NodeId as AkId, Role};
use space3d_i18n::{Language, set_language};

use crate::viewport::gizmo::{self, GizmoMode, Target};

const CTRL: Modifiers = Modifiers {
    ctrl: true,
    command: true,
    ..Modifiers::NONE
};
const CTRL_SHIFT: Modifiers = Modifiers {
    shift: true,
    ..CTRL
};

fn press(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// A harness with a screen reader attached, the cube selected and the view focused by Tab.
fn with_reader() -> Harness {
    let mut h = Harness::new();
    h.egui.enable_accesskit();
    h.selection = Some(h.cube);
    h.frame(vec![], Modifiers::NONE);
    h.frame(vec![press(Key::Tab, Modifiers::NONE)], Modifiers::NONE);
    h.frame(vec![], Modifiers::NONE);
    h
}

fn nodes(h: &Harness) -> &[(AkId, Node)] {
    &h.tree.as_ref().expect("a tree").nodes
}

fn node(h: &Harness, id: AkId) -> &Node {
    &nodes(h).iter().find(|(n, _)| *n == id).expect("a node").1
}

fn with_role(h: &Harness, role: Role) -> Vec<(AkId, &Node)> {
    nodes(h)
        .iter()
        .filter(|(_, n)| n.role() == role)
        .map(|(id, n)| (*id, n))
        .collect()
}

fn labels(h: &Harness, ids: &[AkId]) -> Vec<String> {
    ids.iter()
        .map(|id| node(h, *id).label().unwrap_or_default().to_owned())
        .collect()
}

/// The sentence of the live region, if there is one.
fn said(h: &Harness) -> Option<String> {
    let status = with_role(h, Role::Status);
    let [(_, node)] = status[..] else {
        assert!(status.is_empty(), "one live region at most");
        return None;
    };
    assert_eq!(
        node.live(),
        Some(Live::Polite),
        "polite: never cuts the reader off"
    );
    node.label().map(str::to_owned)
}

#[test]
fn the_gizmo_is_a_list_of_handles_under_the_view() {
    for (language, name, handles) in [
        (
            Language::Fr,
            "Gizmo Déplacer, Cube",
            [
                "Axe X : position 0,00",
                "Axe Y : position 0,00",
                "Axe Z : position 0,00",
            ],
        ),
        (
            Language::En,
            "Move gizmo, Cube",
            [
                "X axis: position 0.00",
                "Y axis: position 0.00",
                "Z axis: position 0.00",
            ],
        ),
    ] {
        set_language(language);
        let mut h = with_reader();
        let lists = with_role(&h, Role::List);
        let [(list_id, list)] = lists[..] else {
            panic!("one gizmo list, got {}", lists.len());
        };
        assert_eq!(list.label(), Some(name));
        assert_eq!(labels(&h, list.children()), handles);
        assert!(
            list.children()
                .iter()
                .all(|id| node(&h, *id).role() == Role::ListItem)
        );
        let view = nodes(&h)
            .iter()
            .find(|(_, n)| n.children().contains(&list_id))
            .expect("the list hangs somewhere");
        assert!(
            view.1
                .label()
                .is_some_and(|l| l.starts_with(&strings::viewport_name())),
            "the list is a child of the view, not of the window: {:?}",
            view.1.label()
        );
        h.frame(vec![], Modifiers::NONE);
    }
    set_language(Language::Fr);
}

#[test]
fn each_handle_says_its_keys() {
    set_language(Language::Fr);
    let h = with_reader();
    let list = with_role(&h, Role::List)[0].1;
    let keys: Vec<_> = list
        .children()
        .iter()
        .map(|id| node(&h, *id).description().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(
        keys[0],
        "Ctrl+Flèche droite : +0,1 ; Ctrl+Flèche gauche : -0,1 ; Maj : grand pas"
    );
    assert!(
        keys[1].contains("Flèche haut") && keys[1].contains("Flèche bas"),
        "{keys:?}"
    );
    assert!(
        keys[2].contains("Page précédente") && keys[2].contains("Page suivante"),
        "{keys:?}"
    );
}

#[test]
fn the_tool_changes_the_values_and_scale_adds_the_three_axes_together() {
    set_language(Language::Fr);
    let mut h = with_reader();
    h.panel.tool = GizmoMode::Rotate;
    h.frame(vec![], Modifiers::NONE);
    let list = with_role(&h, Role::List)[0].1;
    assert_eq!(list.label(), Some("Gizmo Tourner, Cube"));
    assert_eq!(labels(&h, list.children())[2], "Axe Z : rotation 0,0°");
    h.panel.tool = GizmoMode::Scale;
    h.frame(vec![], Modifiers::NONE);
    let list = with_role(&h, Role::List)[0].1;
    let all = labels(&h, list.children());
    assert_eq!(all.len(), 4, "{all:?}");
    assert_eq!(all[0], "Axe X : échelle 1,00");
    assert_eq!(all[3], "Les trois axes : échelle 1,00 ; 1,00 ; 1,00");
}

fn target_at(local: Transform, faces: bool) -> Target {
    Target {
        id: Scene::new().allocate_id(),
        local,
        world: local.matrix(),
        parent_world: glam::DMat4::IDENTITY,
        faces,
    }
}

#[test]
fn the_values_are_the_objects_and_faces_do_not_claim_any() {
    set_language(Language::En);
    let mut local = Transform::from_translation(DVec3::new(1.5, -2.0, 0.25));
    local.rotation = glam::DQuat::from_rotation_y(30f64.to_radians());
    local.scale = DVec3::new(2.0, 1.0, 0.5);
    let say = |mode, faces| {
        let words = gizmo::spoken(mode, &target_at(local, faces), "Hull");
        let labels: Vec<_> = words.handles.iter().map(|h| h.label.clone()).collect();
        (words.name, labels)
    };
    assert_eq!(
        say(GizmoMode::Move, false).1,
        [
            "X axis: position 1.50",
            "Y axis: position -2.00",
            "Z axis: position 0.25"
        ]
    );
    assert_eq!(
        say(GizmoMode::Rotate, false).1,
        [
            "X axis: rotation 0.0°",
            "Y axis: rotation 30.0°",
            "Z axis: rotation 0.0°"
        ]
    );
    assert_eq!(say(GizmoMode::Scale, false).1[2], "Z axis: scale 0.50");
    // A frame of selected faces is not the object: no number is better than a wrong one.
    let (name, labels) = say(GizmoMode::Move, true);
    assert_eq!(name, "Move gizmo, selected elements of Hull");
    assert_eq!(labels, ["X axis", "Y axis", "Z axis"]);
    set_language(Language::Fr);
}

#[test]
fn numbers_are_spoken_in_the_language_and_never_minus_zero() {
    set_language(Language::Fr);
    assert_eq!(strings::number(1.5, 2), "1,50");
    assert_eq!(strings::number(-0.001, 2), "0,00");
    assert_eq!(strings::number(-0.1, 1), "-0,1");
    set_language(Language::En);
    assert_eq!(strings::number(1.5, 2), "1.50");
    assert_eq!(strings::number(-0.0, 1), "0.0");
    set_language(Language::Fr);
}

#[test]
fn nothing_is_announced_until_a_step_is_made() {
    let mut h = with_reader();
    assert_eq!(said(&h), None);
    h.frame(
        vec![press(Key::ArrowRight, Modifiers::NONE)],
        Modifiers::NONE,
    );
    assert_eq!(said(&h), None, "the camera arrows are not gizmo steps");
}

#[test]
fn a_keyboard_step_is_announced_with_what_it_did_and_the_new_values() {
    set_language(Language::Fr);
    let mut h = with_reader();
    h.frame(vec![press(Key::ArrowRight, CTRL)], CTRL);
    h.frame(vec![], Modifiers::NONE);
    assert_eq!(
        said(&h).as_deref(),
        Some("Déplacé sur X de +0,1. Position 0,10 ; 0,00 ; 0,00")
    );
    h.frame(vec![press(Key::PageDown, CTRL_SHIFT)], CTRL_SHIFT);
    assert_eq!(
        said(&h).as_deref(),
        Some("Déplacé sur Z de -1,0. Position 0,00 ; 0,00 ; -1,00"),
        "the scene is not edited by this harness, so the values start again from the origin"
    );
    set_language(Language::En);
    h.panel.tool = GizmoMode::Rotate;
    h.frame(vec![press(Key::ArrowUp, CTRL)], CTRL);
    assert_eq!(
        said(&h).as_deref(),
        Some("Turned around Y by +5°. Rotation 0.0° ; 5.0° ; 0.0°")
    );
    h.panel.tool = GizmoMode::Scale;
    h.frame(vec![press(Key::Home, CTRL)], CTRL);
    assert_eq!(
        said(&h).as_deref(),
        Some("Uniform scale, ×1.10. Scale 1.10 ; 1.10 ; 1.10")
    );
    h.frame(vec![press(Key::End, CTRL)], CTRL);
    assert_eq!(
        said(&h).as_deref(),
        Some("Uniform scale, ÷1.10. Scale 0.91 ; 0.91 ; 0.91")
    );
    h.frame(vec![press(Key::ArrowLeft, CTRL_SHIFT)], CTRL_SHIFT);
    assert_eq!(
        said(&h).as_deref(),
        Some("Scaled on X, ÷1.61. Scale 0.62 ; 1.00 ; 1.00")
    );
    set_language(Language::Fr);
}

#[test]
fn a_step_on_faces_says_what_it_did_but_no_values() {
    set_language(Language::Fr);
    let mut h = with_reader();
    h.faces = vec![0];
    h.frame(vec![press(Key::Num2, Modifiers::NONE)], Modifiers::NONE);
    h.frame(vec![press(Key::ArrowRight, CTRL)], CTRL);
    let list = with_role(&h, Role::List)[0].1;
    assert_eq!(
        labels(&h, list.children())[0],
        "Axe X",
        "no value for faces"
    );
    assert_eq!(said(&h).as_deref(), Some("Déplacé sur X de +0,1"));
}

#[test]
fn the_announcement_is_dropped_when_another_object_is_selected() {
    set_language(Language::Fr);
    let mut h = with_reader();
    h.frame(vec![press(Key::ArrowRight, CTRL)], CTRL);
    assert!(said(&h).is_some());
    h.selection = None;
    h.frame(vec![], Modifiers::NONE);
    assert_eq!(said(&h), None, "nothing selected: no stale sentence");
    assert!(with_role(&h, Role::List).is_empty(), "and no gizmo either");
}

#[test]
fn the_nodes_do_not_take_the_pointer_or_the_focus_from_the_view() {
    let mut h = with_reader();
    h.hover();
    let (_, requests) = h.frame(vec![press(Key::ArrowRight, CTRL)], CTRL);
    assert_eq!(
        requests.len(),
        1,
        "the view still owns the keyboard: {requests:?}"
    );
    let ours = nodes(&h)
        .iter()
        .filter(|(_, n)| matches!(n.role(), Role::List | Role::ListItem | Role::Status))
        .count();
    assert_eq!(ours, 1 + 3 + 1, "list, three handles, live region");
    let view = h.panel.shows_keyboard_focus();
    assert!(view, "the focus ring is still there");
}
