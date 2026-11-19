//! Several selected faces: Shift+click, the region / individual switch and the gizmo pivot.

use super::*;
use crate::viewport::gizmo;
use space3d_core::RegionMode;

/// A cube seen from +Z in face mode, with its front and top faces selected.
fn two_faces() -> (Harness, [u32; 2]) {
    let cube = PrimitiveKind::Cube.mesh();
    let facing = |dir: DVec3| {
        cube.faces()
            .find(|&f| cube.face_normal(f).dot(dir) > 0.99)
            .unwrap()
            .index() as u32
    };
    let faces = [facing(DVec3::Z), facing(DVec3::Y)];
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    h.faces = faces.to_vec();
    h.hover();
    h.frame(vec![key(Key::Num2)], Modifiers::NONE);
    (h, faces)
}

fn context(h: &Harness) -> ViewportContext<'_> {
    ViewportContext {
        scene: &h.scene,
        selection: h.selection,
        faces: &h.faces,
        elements: &h.elements,
        mesh_preview: &None,
        modifier_preview: &None,
        preview: None,
        view: Some(test_view()),
    }
}

fn click_with(h: &mut Harness, at: egui::Pos2, mods: Modifiers) -> Vec<EditRequest> {
    let mut all = Vec::new();
    for events in [
        vec![Event::PointerMoved(at)],
        vec![button(at, PointerButton::Primary, true, mods)],
        vec![button(at, PointerButton::Primary, false, mods)],
    ] {
        all.extend(h.frame(events, mods).1);
    }
    all
}

#[test]
fn shift_click_toggles_a_face_and_a_plain_click_replaces_the_selection() {
    let (mut h, _) = two_faces();
    let at = pos2(230.0, 180.0);
    let plain = click_with(&mut h, at, Modifiers::NONE);
    let [EditRequest::SelectFace(node, face)] = plain.as_slice() else {
        panic!("plain click: {plain:?}");
    };
    let shift = click_with(&mut h, at, Modifiers::SHIFT);
    assert_eq!(shift, vec![EditRequest::ToggleFace(*node, *face)]);
    // In object mode Shift+click still selects whole objects.
    h.frame(vec![key(Key::Num1)], Modifiers::NONE);
    let object = click_with(&mut h, at, Modifiers::SHIFT);
    assert_eq!(object, vec![EditRequest::Select(Some(h.cube))]);
}

#[test]
fn the_region_switch_shows_with_several_faces_and_goes_to_the_operators() {
    let (mut h, faces) = two_faces();
    h.frame(vec![], Modifiers::NONE);
    let switch = h.panel.mode_rect.expect("two faces: the switch is drawn");
    let tools = h.panel.tool_rects.clone();
    let extrude = tools
        .iter()
        .find(|(op, _)| *op == MeshOp::Extrude)
        .unwrap()
        .1;
    let request = |h: &mut Harness| h.click(extrude.center());
    let cube = h.cube;
    let expected = |mode| {
        vec![EditRequest::MeshOp {
            node: cube,
            faces: faces.to_vec(),
            op: MeshOp::Extrude,
            amount: 0.5,
            mode,
            shape: space3d_core::BevelShape::default(),
        }]
    };
    assert_eq!(request(&mut h), expected(RegionMode::Region), "default");

    assert!(
        h.click(switch.center()).is_empty(),
        "the switch only toggles"
    );
    h.frame(vec![], Modifiers::NONE);
    assert_eq!(request(&mut h), expected(RegionMode::Individual));
    h.click(switch.center());
    h.frame(vec![], Modifiers::NONE);
    assert_eq!(request(&mut h), expected(RegionMode::Region), "and back");

    h.faces.truncate(1);
    h.frame(vec![], Modifiers::NONE);
    assert!(h.panel.mode_rect.is_none(), "one face: nothing to choose");
}

#[test]
fn the_gizmo_sits_at_the_centre_of_the_selected_faces_and_moves_them_all() {
    let (mut h, faces) = two_faces();
    // The front and top faces share an edge: 6 distinct vertices, averaging to (0, 1/3, 1/3).
    let target = h.panel.gizmo_target(&context(&h)).expect("target");
    let pivot = DVec3::new(0.0, 1.0 / 3.0, 1.0 / 3.0);
    assert!(target.faces);
    assert!(
        (target.local.translation - pivot).length() < 1e-12,
        "{:?}",
        target.local.translation
    );

    // Drag the X handle: the requests carry the whole selection.
    let (view, rect) = (test_view(), Harness::rect());
    let start = view.project(pivot, rect).unwrap();
    let on_handle = (6..200)
        .map(|dx| pos2(start.x + dx as f32, start.y))
        .find(|&p| gizmo::hit_test(&view, rect, GizmoMode::Move, &target, p) == Some(0))
        .expect("the X handle starts right of the pivot");
    let requests = h.drag(
        on_handle,
        &[
            on_handle + Vec2::new(10.0, 0.0),
            on_handle + Vec2::new(40.0, 0.0),
        ],
        Modifiers::NONE,
    );
    let carries_all = |r: &EditRequest| match r {
        EditRequest::PreviewFace { faces: f, .. } | EditRequest::CommitFace { faces: f, .. } => {
            Some(f.as_slice() == faces.as_slice())
        }
        _ => None,
    };
    let seen: Vec<bool> = requests.iter().filter_map(carries_all).collect();
    assert!(seen.len() >= 3 && seen.iter().all(|&b| b), "{requests:?}");
    assert!(matches!(
        requests.last(),
        Some(EditRequest::CommitFace { .. })
    ));
}
