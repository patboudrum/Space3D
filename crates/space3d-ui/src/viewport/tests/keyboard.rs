//! Selecting objects and driving the gizmo from the keyboard (E9.6h).

use super::*;
use crate::strings;
use space3d_core::{Scene, Transform};

use crate::viewport::keys::step_selection;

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

/// A harness whose view was reached with Tab, with the cube selected.
fn focused_on_cube() -> Harness {
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    h.frame(vec![], Modifiers::NONE);
    h.frame(vec![press(Key::Tab, Modifiers::NONE)], Modifiers::NONE);
    h.frame(vec![], Modifiers::NONE);
    assert!(h.panel.keyboard_focus);
    h
}

fn commits(requests: &[EditRequest]) -> Vec<Transform> {
    requests
        .iter()
        .filter_map(|r| match r {
            EditRequest::Commit { to, .. } => Some(*to),
            _ => None,
        })
        .collect()
}

#[test]
fn ctrl_arrows_move_the_selected_object_one_step_at_a_time() {
    let mut h = focused_on_cube();
    let (_, requests) = h.frame(vec![press(Key::ArrowRight, CTRL)], CTRL);
    let [to] = commits(&requests)[..] else {
        panic!("one undo step per key press: {requests:?}");
    };
    assert!(
        (to.translation - DVec3::new(0.1, 0.0, 0.0)).length() < 1e-9,
        "{to:?}"
    );
    let (_, requests) = h.frame(vec![press(Key::ArrowDown, CTRL)], CTRL);
    let [to] = commits(&requests)[..] else {
        panic!("{requests:?}");
    };
    assert!((to.translation - DVec3::new(0.0, -0.1, 0.0)).length() < 1e-9);
    let (_, requests) = h.frame(vec![press(Key::PageUp, CTRL_SHIFT)], CTRL_SHIFT);
    let [to] = commits(&requests)[..] else {
        panic!("{requests:?}");
    };
    assert!(
        (to.translation - DVec3::new(0.0, 0.0, 1.0)).length() < 1e-9,
        "Shift = a big step"
    );
}

#[test]
fn the_step_follows_the_tool() {
    let mut h = focused_on_cube();
    h.frame(vec![press(Key::E, Modifiers::NONE)], Modifiers::NONE);
    let (_, requests) = h.frame(vec![press(Key::ArrowUp, CTRL)], CTRL);
    let [to] = commits(&requests)[..] else {
        panic!("{requests:?}");
    };
    assert!(
        to.rotation.angle_between(glam::DQuat::IDENTITY) > 0.05,
        "{to:?}"
    );
    assert_eq!(to.translation, DVec3::ZERO);
    h.frame(vec![press(Key::R, Modifiers::NONE)], Modifiers::NONE);
    let (_, requests) = h.frame(vec![press(Key::Home, CTRL)], CTRL);
    let [to] = commits(&requests)[..] else {
        panic!("{requests:?}");
    };
    assert!(
        (to.scale - DVec3::splat(1.1)).length() < 1e-9,
        "Ctrl+Home scales all axes"
    );
}

#[test]
fn ctrl_home_is_the_gizmo_not_the_camera_and_plain_keys_stay_the_cameras() {
    let mut h = focused_on_cube();
    h.frame(vec![press(Key::R, Modifiers::NONE)], Modifiers::NONE);
    let (frame, _) = h.frame(vec![press(Key::Home, CTRL)], CTRL);
    assert!(!frame.reset, "Ctrl+Home must not also reset the view");
    let (frame, requests) = h.frame(
        vec![press(Key::ArrowRight, Modifiers::NONE)],
        Modifiers::NONE,
    );
    assert!(frame.orbit[0] > 0.0);
    assert!(
        commits(&requests).is_empty(),
        "arrows alone never edit the scene"
    );
    // Ctrl+Alt is not a gizmo step.
    let ctrl_alt = Modifiers { alt: true, ..CTRL };
    let (_, requests) = h.frame(vec![press(Key::ArrowRight, ctrl_alt)], ctrl_alt);
    assert!(commits(&requests).is_empty());
}

#[test]
fn no_selection_or_no_keyboard_means_no_step() {
    let mut h = focused_on_cube();
    h.selection = None;
    let (_, requests) = h.frame(vec![press(Key::ArrowRight, CTRL)], CTRL);
    assert!(requests.is_empty(), "nothing selected: {requests:?}");
    // Not focused and the pointer elsewhere: the keys are not the view's.
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    h.frame(vec![], Modifiers::NONE);
    let (_, requests) = h.frame(vec![press(Key::ArrowRight, CTRL)], CTRL);
    assert!(commits(&requests).is_empty(), "{requests:?}");
}

#[test]
fn a_step_on_selected_faces_commits_a_face_move() {
    let mut h = focused_on_cube();
    h.faces = vec![0];
    h.frame(vec![press(Key::Num2, Modifiers::NONE)], Modifiers::NONE);
    let (_, requests) = h.frame(vec![press(Key::ArrowRight, CTRL)], CTRL);
    let [EditRequest::CommitFace { faces, delta, .. }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    assert_eq!(faces, &[0]);
    assert!(
        (delta.w_axis.truncate() - DVec3::new(0.1, 0.0, 0.0)).length() < 1e-9,
        "{delta:?}"
    );
}

#[test]
fn n_steps_through_the_objects_and_the_gap_after_the_last() {
    let mut h = focused_on_cube();
    h.selection = None;
    let cube = h.cube;
    let (_, requests) = h.frame(vec![press(Key::N, Modifiers::NONE)], Modifiers::NONE);
    assert_eq!(requests, vec![EditRequest::Select(Some(cube))]);
    h.selection = Some(cube);
    let (_, requests) = h.frame(vec![press(Key::N, Modifiers::NONE)], Modifiers::NONE);
    assert_eq!(
        requests,
        vec![EditRequest::Select(None)],
        "one object: next is nothing"
    );
    let (_, requests) = h.frame(vec![press(Key::N, Modifiers::SHIFT)], Modifiers::SHIFT);
    assert_eq!(
        requests,
        vec![EditRequest::Select(None)],
        "previous of the cube wraps to nothing"
    );
}

#[test]
fn the_order_is_the_hierarchys_and_wraps() {
    let mut scene = Scene::new();
    let mut history = space3d_core::History::default();
    let mut add = |name: &str, parent: Option<NodeId>| {
        let id = scene.allocate_id();
        let cmd = AddNode::new(id, name, NodeKind::Group).under(parent);
        history.execute(&mut scene, cmd).unwrap();
        id
    };
    let (a, b) = (add("a", None), add("b", None));
    let a1 = add("a1", Some(a));
    let order = [a, a1, b];
    let walk = |from, fwd| step_selection(&scene, from, fwd);
    assert_eq!(walk(None, true), Some(a));
    assert_eq!(
        walk(Some(a), true),
        Some(a1),
        "children come right after their parent"
    );
    assert_eq!(walk(Some(a1), true), Some(b));
    assert_eq!(walk(Some(b), true), None);
    assert_eq!(walk(None, false), Some(b));
    for pair in order.windows(2) {
        assert_eq!(walk(Some(pair[1]), false), Some(pair[0]));
    }
    assert_eq!(walk(Some(a), false), None);
    // An empty scene has nothing to select.
    assert_eq!(step_selection(&Scene::new(), None, true), None);
}

#[test]
fn the_selection_and_the_tool_are_named_for_screen_readers_and_shown_with_the_ring() {
    let mut h = focused_on_cube();
    let expected = strings::viewport_state(Some("Cube"), &strings::tool_move());
    assert!(h.texts.contains(&expected), "{:?}", h.texts);
    h.selection = None;
    h.frame(vec![press(Key::R, Modifiers::NONE)], Modifiers::NONE);
    h.frame(vec![], Modifiers::NONE);
    let none = strings::viewport_state(None, &strings::tool_scale());
    assert!(h.texts.contains(&none), "{:?}", h.texts);
    assert_ne!(expected, none);
}

#[test]
fn under_the_pointer_ctrl_home_does_not_reset_the_camera_but_home_does() {
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    h.hover();
    let (frame, _) = h.frame(vec![press(Key::Home, CTRL)], CTRL);
    assert!(!frame.reset, "Ctrl+Home is the gizmo's");
    let (frame, _) = h.frame(vec![press(Key::Home, Modifiers::NONE)], Modifiers::NONE);
    assert!(frame.reset);
}

#[test]
fn a_key_step_during_a_pointer_drag_of_the_gizmo_is_ignored() {
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    h.hover();
    let context = ViewportContext {
        scene: &h.scene,
        selection: h.selection,
        faces: &h.faces,
        elements: &h.elements,
        mesh_preview: &None,
        modifier_preview: &None,
        preview: None,
        view: Some(test_view()),
    };
    let target = h.panel.gizmo_target(&context).expect("target");
    let (view, rect) = (test_view(), Harness::rect());
    let start = view.project(DVec3::ZERO, rect).unwrap();
    let on_handle = (6..200)
        .map(|dx| pos2(start.x + dx as f32, start.y))
        .find(|&p| gizmo::hit_test(&view, rect, GizmoMode::Move, &target, p) == Some(0))
        .expect("the X handle starts right of the pivot");
    let none = Modifiers::NONE;
    h.frame(vec![Event::PointerMoved(on_handle)], none);
    h.frame(
        vec![button(on_handle, PointerButton::Primary, true, none)],
        none,
    );
    let more = on_handle + Vec2::new(20.0, 0.0);
    h.frame(vec![Event::PointerMoved(more)], none);
    let (_, during) = h.frame(vec![press(Key::ArrowUp, CTRL)], CTRL);
    assert!(
        commits(&during).is_empty(),
        "nothing is recorded before the drag ends: {during:?}"
    );
    let (_, end) = h.frame(
        vec![button(more, PointerButton::Primary, false, none)],
        none,
    );
    let [to] = commits(&end)[..] else {
        panic!("{end:?}");
    };
    assert!(to.translation.x > 0.0 && to.translation.y == 0.0, "{to:?}");
}
