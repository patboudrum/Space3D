//! Operators with a live value: previews while a field is dragged, and the B / I / Shift+E modal.

use super::elements::select_front_bottom_edge;
use super::*;
use space3d_core::{BevelShape, RegionMode};

fn key_with(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn moved(x: f32) -> Vec<Event> {
    vec![Event::PointerMoved(pos2(x, 250.0))]
}

fn mesh_op(h: &Harness, op: MeshOp, amount: f64) -> EditRequest {
    EditRequest::MeshOp {
        node: h.cube,
        faces: h.faces.clone(),
        op,
        amount,
        mode: RegionMode::Region,
        shape: BevelShape::default(),
    }
}

fn preview(request: EditRequest) -> EditRequest {
    EditRequest::PreviewOp(Box::new(request))
}

#[test]
fn a_key_starts_an_operator_that_follows_the_pointer_and_a_click_applies_it() {
    let mut h = face_harness(); // pointer at x = 300
    assert!(h.frame(vec![key(Key::B)], Modifiers::NONE).1.is_empty());
    assert_eq!(
        h.frame(moved(350.0), Modifiers::NONE).1,
        [preview(mesh_op(&h, MeshOp::Bevel, 0.6))],
        "0.1 + 50 px / 100"
    );
    assert_eq!(
        h.frame(moved(310.0), Modifiers::NONE).1,
        [preview(mesh_op(&h, MeshOp::Bevel, 0.2))]
    );
    assert!(
        h.frame(moved(310.0), Modifiers::NONE).1.is_empty(),
        "no change, no preview"
    );
    let at = pos2(310.0, 250.0);
    let press = h.frame(
        vec![button(at, PointerButton::Primary, true, Modifiers::NONE)],
        Modifiers::NONE,
    );
    let release = h.frame(
        vec![button(at, PointerButton::Primary, false, Modifiers::NONE)],
        Modifiers::NONE,
    );
    assert!(press.1.is_empty(), "{:?}", press.1);
    assert_eq!(
        release.1,
        [mesh_op(&h, MeshOp::Bevel, 0.2)],
        "the click applies the value and selects nothing"
    );
    // The applied value is the starting point of the next bevel.
    h.frame(vec![key(Key::B)], Modifiers::NONE);
    assert_eq!(
        h.frame(vec![], Modifiers::NONE).1,
        [preview(mesh_op(&h, MeshOp::Bevel, 0.2))]
    );
}

#[test]
fn escape_cancels_the_operator_and_enter_applies_it() {
    let mut h = face_harness();
    h.frame(vec![key(Key::I)], Modifiers::NONE);
    assert_eq!(
        h.frame(moved(330.0), Modifiers::NONE).1,
        [preview(mesh_op(&h, MeshOp::Inset, 0.5))]
    );
    assert_eq!(
        h.frame(vec![key(Key::Escape)], Modifiers::NONE).1,
        [EditRequest::CancelPreview]
    );
    assert!(h.frame(moved(400.0), Modifiers::NONE).1.is_empty(), "over");

    h.frame(vec![key(Key::I)], Modifiers::NONE);
    h.frame(moved(420.0), Modifiers::NONE); // the pointer was at 400 when it started
    assert_eq!(
        h.frame(vec![key(Key::Enter)], Modifiers::NONE).1,
        [mesh_op(&h, MeshOp::Inset, 0.4)]
    );
}

#[test]
fn shift_e_extrudes_and_plain_e_still_picks_the_rotate_tool() {
    let mut h = face_harness();
    h.frame(vec![key_with(Key::E, Modifiers::SHIFT)], Modifiers::SHIFT);
    assert_eq!(
        h.frame(vec![], Modifiers::NONE).1,
        [preview(mesh_op(&h, MeshOp::Extrude, 0.5))]
    );
    h.frame(vec![key(Key::Escape)], Modifiers::NONE);
    assert_eq!(h.panel.tool, GizmoMode::Move);
    h.frame(vec![key(Key::E)], Modifiers::NONE);
    assert_eq!(h.panel.tool, GizmoMode::Rotate);
}

#[test]
fn the_shortcuts_do_nothing_without_a_fitting_selection() {
    // Object mode: no operator on faces.
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    h.faces = vec![front_face()];
    h.hover();
    for k in [Key::B, Key::I] {
        h.frame(vec![key(k)], Modifiers::NONE);
        assert!(h.frame(moved(340.0), Modifiers::NONE).1.is_empty());
    }
    // Face mode without a face.
    let mut h = face_harness();
    h.faces.clear();
    h.frame(vec![key(Key::B)], Modifiers::NONE);
    assert!(h.frame(moved(340.0), Modifiers::NONE).1.is_empty());
    // Edge mode: only the bevel exists.
    let mut h = select_front_bottom_edge();
    h.frame(vec![key(Key::I)], Modifiers::NONE);
    assert!(h.frame(moved(340.0), Modifiers::NONE).1.is_empty());
}

#[test]
fn b_bevels_the_selected_edges_with_a_preview() {
    let mut h = select_front_bottom_edge();
    h.frame(vec![key(Key::B)], Modifiers::NONE);
    let (_, requests) = h.frame(moved(340.0), Modifiers::NONE);
    let [EditRequest::PreviewOp(op)] = requests.as_slice() else {
        panic!("one preview expected");
    };
    let EditRequest::BevelEdges {
        node,
        edges,
        amount,
        ..
    } = op.as_ref()
    else {
        panic!("an edge bevel expected: {op:?}");
    };
    assert_eq!((*node, edges.len()), (h.cube, 1));
    assert!((amount - 0.5).abs() < 1e-9, "{amount}");
}

#[test]
fn dragging_a_value_field_previews_and_releasing_drops_the_preview() {
    let mut h = face_harness();
    h.frame(vec![], Modifiers::NONE);
    let (_, bevel) = h.panel.tool_rects[0];
    let at = h
        .panel
        .overlay_rects
        .iter()
        .position(|r| *r == bevel)
        .unwrap();
    let field = h.panel.overlay_rects[at - 1];
    let requests = h.drag(
        field.center(),
        &[
            field.center() + Vec2::new(10.0, 0.0),
            field.center() + Vec2::new(30.0, 0.0),
        ],
        Modifiers::NONE,
    );
    let previews = requests
        .iter()
        .filter(|r| matches!(r, EditRequest::PreviewOp(op) if matches!(**op, EditRequest::MeshOp { op: MeshOp::Bevel, .. })))
        .count();
    assert!(previews >= 2, "{requests:?}");
    assert_eq!(
        requests.last(),
        Some(&EditRequest::CancelPreview),
        "{requests:?}"
    );
    assert!(
        !requests
            .iter()
            .any(|r| matches!(r, EditRequest::MeshOp { .. })),
        "dragging must not apply: {requests:?}"
    );
}
