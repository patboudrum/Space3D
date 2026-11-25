//! Viewport panel: camera gestures, picking, mode / tool shortcuts and gizmo drags, driven by
//! simulated egui events (no GPU, no window).

use egui::{Event, Modifiers, PointerButton, RawInput, Rect, Vec2, pos2};
use glam::DVec3;
use space3d_core::{AddNode, History, MeshOp, NodeId, NodeKind, PrimitiveKind, Scene, Transform};

use super::view::test_view;
use super::*;

const SCREEN: Vec2 = Vec2::new(400.0, 300.0);

struct Harness {
    egui: egui::Context,
    panel: ViewportPanel,
    scene: Scene,
    cube: NodeId,
    selection: Option<NodeId>,
    faces: Vec<u32>,
    elements: space3d_core::ElementSelection,
    /// Every text drawn by the last frame.
    texts: Vec<String>,
    /// A button in a panel beside the view, the focus can go to.
    neighbour: bool,
    /// The accessibility tree of the last frame (when `egui.enable_accesskit()` was called).
    tree: Option<egui::accesskit::TreeUpdate>,
}

impl Harness {
    /// A cube of edge 2 at the origin, seen from (0, 0, 10): about 36 px per unit on screen.
    fn new() -> Self {
        let mut scene = Scene::new();
        let cube = scene.allocate_id();
        History::default()
            .execute(
                &mut scene,
                AddNode::new(cube, "Cube", NodeKind::Mesh(PrimitiveKind::Cube)),
            )
            .unwrap();
        Self {
            egui: egui::Context::default(),
            panel: ViewportPanel::default(),
            scene,
            cube,
            selection: None,
            faces: Vec::new(),
            elements: Default::default(),
            texts: Vec::new(),
            neighbour: false,
            tree: None,
        }
    }

    fn rect() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), SCREEN)
    }

    /// One frame with `events`; returns the camera frame and the requests made.
    fn frame(&mut self, events: Vec<Event>, mods: Modifiers) -> (ViewportFrame, Vec<EditRequest>) {
        let mut events = events;
        events.insert(0, Event::ModifiersChanged(mods));
        let input = RawInput {
            screen_rect: Some(Self::rect()),
            events,
            ..Default::default()
        };
        let context = ViewportContext {
            scene: &self.scene,
            selection: self.selection,
            faces: &self.faces,
            elements: &self.elements,
            mesh_preview: &None,
            modifier_preview: &None,
            preview: None,
            view: Some(test_view()),
        };
        let mut out = Vec::new();
        self.panel.begin_frame();
        let panel = &mut self.panel;
        let neighbour = self.neighbour;
        let mut output = self.egui.run_ui(input, |ui| {
            if neighbour {
                egui::Panel::right("neighbour").show(ui, |ui| {
                    let _ = ui.button("beside");
                });
            }
            panel.show(ui, &context, &mut out);
        });
        output.textures_delta.clear(); // no GPU in tests
        self.tree = output.platform_output.accesskit_update.take();
        self.texts = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        (self.panel.take_frame().expect("viewport drew"), out)
    }

    /// Parks the pointer over the viewport (egui knows what is hovered one frame later).
    fn hover(&mut self) {
        self.frame(
            vec![Event::PointerMoved(pos2(300.0, 250.0))],
            Modifiers::NONE,
        );
    }

    fn click(&mut self, at: egui::Pos2) -> Vec<EditRequest> {
        let mods = Modifiers::NONE;
        let mut all = Vec::new();
        for events in [
            vec![Event::PointerMoved(at)],
            vec![button(at, PointerButton::Primary, true, mods)],
            vec![button(at, PointerButton::Primary, false, mods)],
        ] {
            all.extend(self.frame(events, mods).1);
        }
        all
    }

    /// Press at `from`, move through `path`, release at the last point.
    fn drag(&mut self, from: egui::Pos2, path: &[egui::Pos2], mods: Modifiers) -> Vec<EditRequest> {
        let mut all = self.frame(vec![Event::PointerMoved(from)], mods).1;
        all.extend(
            self.frame(vec![button(from, PointerButton::Primary, true, mods)], mods)
                .1,
        );
        for &p in path {
            all.extend(self.frame(vec![Event::PointerMoved(p)], mods).1);
        }
        let last = *path.last().unwrap();
        all.extend(
            self.frame(
                vec![button(last, PointerButton::Primary, false, mods)],
                mods,
            )
            .1,
        );
        all
    }
}

fn button(pos: egui::Pos2, button: PointerButton, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers,
    }
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn middle_drag(mods: Modifiers) -> ViewportFrame {
    let mut h = Harness::new();
    let at = pos2(100.0, 100.0);
    h.frame(vec![Event::PointerMoved(at)], mods);
    h.frame(vec![button(at, PointerButton::Middle, true, mods)], mods);
    h.frame(vec![Event::PointerMoved(pos2(110.0, 90.0))], mods);
    h.frame(vec![Event::PointerMoved(pos2(130.0, 80.0))], mods)
        .0
}

#[test]
fn reports_size_in_pixels() {
    let mut h = Harness::new();
    assert_eq!(h.frame(vec![], Modifiers::NONE).0.size_px, [400, 300]);
}

#[test]
fn middle_drag_orbits_and_shift_middle_drag_pans() {
    let orbit = middle_drag(Modifiers::NONE);
    assert!(orbit.orbit[0] > 0.0 && orbit.orbit[1] < 0.0, "{orbit:?}");
    assert_eq!(orbit.pan, [0.0, 0.0]);
    let pan = middle_drag(Modifiers::SHIFT);
    assert!(pan.pan[0] > 0.0 && pan.pan[1] < 0.0, "{pan:?}");
    assert_eq!(pan.orbit, [0.0, 0.0]);
}

#[test]
fn hidden_viewport_reports_nothing() {
    let mut panel = ViewportPanel::default();
    panel.begin_frame();
    assert!(panel.take_frame().is_none());
}

#[test]
fn clicking_an_object_selects_it_and_clicking_the_void_clears() {
    let mut h = Harness::new();
    let cube = h.cube;
    assert_eq!(
        h.click(pos2(230.0, 180.0)),
        vec![EditRequest::Select(Some(cube))]
    );
    assert_eq!(h.click(pos2(20.0, 200.0)), vec![EditRequest::Select(None)]);
}

#[test]
fn face_mode_selects_the_face_under_the_pointer() {
    let mut h = Harness::new();
    h.hover();
    h.frame(vec![key(Key::Num2)], Modifiers::NONE);
    assert_eq!(h.panel.select_mode(), SelectMode::Face);
    let requests = h.click(pos2(230.0, 180.0));
    let [EditRequest::SelectFace(node, face)] = requests.as_slice() else {
        panic!("expected one face selection, got {requests:?}");
    };
    assert_eq!(*node, h.cube);
    // The camera looks down -Z, so the face hit is the cube's +Z face.
    let mesh = PrimitiveKind::Cube.mesh();
    let hit = mesh.faces().nth(*face as usize).unwrap();
    assert!(mesh.face_normal(hit).dot(DVec3::Z) > 0.99);
}

#[test]
fn leaving_face_mode_drops_the_face_but_keeps_the_object() {
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    h.faces = vec![3];
    h.hover();
    h.frame(vec![key(Key::Num2)], Modifiers::NONE);
    let (_, requests) = h.frame(vec![key(Key::Num1)], Modifiers::NONE);
    assert_eq!(h.panel.select_mode(), SelectMode::Object);
    assert_eq!(requests, vec![EditRequest::Select(Some(h.cube))]);
}

#[test]
fn delete_key_removes_the_selection_while_hovering_the_viewport() {
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    h.frame(
        vec![Event::PointerMoved(pos2(300.0, 250.0))],
        Modifiers::NONE,
    );
    let (_, requests) = h.frame(vec![key(Key::Delete)], Modifiers::NONE);
    assert_eq!(requests, vec![EditRequest::Remove(h.cube)]);
}

#[test]
fn tool_shortcuts_switch_the_gizmo() {
    let mut h = Harness::new();
    h.frame(
        vec![Event::PointerMoved(pos2(300.0, 250.0))],
        Modifiers::NONE,
    );
    for (k, tool) in [
        (Key::E, GizmoMode::Rotate),
        (Key::R, GizmoMode::Scale),
        (Key::W, GizmoMode::Move),
    ] {
        h.frame(vec![key(k)], Modifiers::NONE);
        assert_eq!(h.panel.tool, tool);
    }
}

#[test]
fn dragging_the_x_handle_previews_then_commits_one_move() {
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    // The X handle runs from the cube centre (200, 150) about 90 px to the right.
    let requests = h.drag(
        pos2(245.0, 150.0),
        &[pos2(255.0, 150.0), pos2(285.0, 150.0)],
        Modifiers::NONE,
    );
    assert!(
        !requests.iter().any(|r| matches!(r, EditRequest::Select(_))),
        "a gizmo drag must not change the selection: {requests:?}"
    );
    let previews: Vec<_> = requests
        .iter()
        .filter_map(|r| match r {
            EditRequest::Preview(_, t) => Some(*t),
            _ => None,
        })
        .collect();
    assert!(!previews.is_empty(), "no preview: {requests:?}");
    let [.., EditRequest::Commit { node, from, to }] = requests.as_slice() else {
        panic!("the drag must end with one commit: {requests:?}");
    };
    assert_eq!(*node, h.cube);
    assert_eq!(*from, Transform::IDENTITY);
    assert!(to.translation.x > 0.5, "moved right: {:?}", to.translation);
    assert!(to.translation.y.abs() < 1e-6 && to.translation.z.abs() < 1e-6);
    assert_eq!(previews.last(), Some(to), "the commit is the last preview");
}

#[test]
fn escape_cancels_a_drag_without_committing() {
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    let from = pos2(245.0, 150.0);
    h.frame(vec![Event::PointerMoved(from)], Modifiers::NONE);
    h.frame(
        vec![button(from, PointerButton::Primary, true, Modifiers::NONE)],
        Modifiers::NONE,
    );
    h.frame(
        vec![Event::PointerMoved(pos2(275.0, 150.0))],
        Modifiers::NONE,
    );
    let (_, escape) = h.frame(vec![key(Key::Escape)], Modifiers::NONE);
    assert!(escape.contains(&EditRequest::CancelPreview), "{escape:?}");
    let (_, release) = h.frame(
        vec![button(
            pos2(275.0, 150.0),
            PointerButton::Primary,
            false,
            Modifiers::NONE,
        )],
        Modifiers::NONE,
    );
    assert!(
        !release
            .iter()
            .any(|r| matches!(r, EditRequest::Commit { .. })),
        "{release:?}"
    );
}

#[test]
fn clicking_a_handle_without_dragging_neither_selects_nor_moves() {
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    assert!(h.click(pos2(245.0, 150.0)).is_empty());
}

#[test]
fn alt_drag_orbits_instead_of_using_the_gizmo() {
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    let mods = Modifiers::ALT;
    let requests = h.drag(
        pos2(245.0, 150.0),
        &[pos2(255.0, 150.0), pos2(285.0, 150.0)],
        mods,
    );
    assert!(requests.is_empty(), "{requests:?}");
}

#[test]
fn face_tools_appear_only_with_a_face_in_face_mode_and_request_operators() {
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    h.faces = vec![2];
    h.frame(
        vec![Event::PointerMoved(pos2(300.0, 250.0))],
        Modifiers::NONE,
    );
    assert!(h.panel.tool_rects.is_empty(), "object mode: no face tools");

    h.frame(vec![key(Key::Num2)], Modifiers::NONE);
    h.frame(vec![], Modifiers::NONE);
    let rects = h.panel.tool_rects.clone();
    let ops: Vec<_> = rects.iter().map(|(op, _)| *op).collect();
    assert_eq!(ops, [MeshOp::Bevel, MeshOp::Inset, MeshOp::Extrude]);

    for (op, rect, amount) in [
        (MeshOp::Extrude, rects[2].1, 0.5),
        (MeshOp::Inset, rects[1].1, 0.2),
        (MeshOp::Bevel, rects[0].1, 0.1),
    ] {
        let requests = h.click(rect.center());
        assert_eq!(
            requests,
            vec![EditRequest::MeshOp {
                node: h.cube,
                faces: vec![2],
                op,
                amount,
                mode: space3d_core::RegionMode::Region,
                shape: space3d_core::BevelShape::default(),
            }],
            "{op:?} must not also select anything"
        );
    }

    h.faces.clear();
    h.frame(vec![], Modifiers::NONE);
    assert!(h.panel.tool_rects.is_empty(), "no face: no face tools");
}

/// Index of the cube face looking at the camera (+Z).
fn front_face() -> u32 {
    let cube = PrimitiveKind::Cube.mesh();
    cube.faces()
        .find(|&f| cube.face_normal(f).dot(DVec3::Z) > 0.99)
        .unwrap()
        .index() as u32
}

/// A harness in face mode with the front face selected.
fn face_harness() -> Harness {
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    h.faces = vec![front_face()];
    h.hover();
    h.frame(vec![key(Key::Num2)], Modifiers::NONE);
    h
}

#[test]
fn in_face_mode_the_gizmo_moves_the_face_not_the_object() {
    let mut h = face_harness();
    let face = front_face();
    let requests = h.drag(
        pos2(245.0, 150.0),
        &[pos2(255.0, 150.0), pos2(285.0, 150.0)],
        Modifiers::NONE,
    );
    assert!(
        !requests.iter().any(|r| matches!(
            r,
            EditRequest::Select(_) | EditRequest::SelectFace(..) | EditRequest::Preview(..)
        ) || matches!(r, EditRequest::Commit { .. })),
        "the object must not be touched: {requests:?}"
    );
    let previews = requests
        .iter()
        .filter(|r| matches!(r, EditRequest::PreviewFace { .. }))
        .count();
    assert!(previews >= 2, "live preview missing: {requests:?}");
    let [
        ..,
        EditRequest::CommitFace {
            node,
            faces: f,
            delta,
        },
    ] = requests.as_slice()
    else {
        panic!("the drag must end with one face commit: {requests:?}");
    };
    assert_eq!((*node, f.as_slice()), (h.cube, [face].as_slice()));
    let shift = delta.w_axis.truncate();
    assert!(shift.x > 0.5, "moved right: {shift:?}");
    assert!(shift.y.abs() < 1e-6 && shift.z.abs() < 1e-6, "{shift:?}");
    assert_eq!(
        delta.transform_vector3(DVec3::Y),
        DVec3::Y,
        "pure translation"
    );
}

#[test]
fn face_gizmo_is_centred_on_the_face_and_other_tools_work() {
    let mut h = face_harness();
    // Same drag with the Scale tool (key R): the face is scaled about its own centre.
    h.hover();
    h.frame(vec![key(Key::R)], Modifiers::NONE);
    let requests = h.drag(
        pos2(245.0, 150.0),
        &[pos2(255.0, 150.0), pos2(300.0, 150.0)],
        Modifiers::SHIFT,
    );
    let [.., EditRequest::CommitFace { delta, .. }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    // The face centre (0, 0, 1) is the fixed point of a scale about the centre.
    let centre = delta.transform_point3(DVec3::new(0.0, 0.0, 1.0));
    assert!(
        centre.distance(DVec3::new(0.0, 0.0, 1.0)) < 1e-9,
        "{centre:?}"
    );
    let corner = delta.transform_point3(DVec3::new(1.0, 1.0, 1.0));
    assert!(corner.x > 1.05 && corner.y > 1.05, "grew: {corner:?}");
}

#[test]
fn escape_cancels_a_face_drag() {
    let mut h = face_harness();
    let from = pos2(245.0, 150.0);
    h.frame(vec![Event::PointerMoved(from)], Modifiers::NONE);
    h.frame(
        vec![button(from, PointerButton::Primary, true, Modifiers::NONE)],
        Modifiers::NONE,
    );
    h.frame(
        vec![Event::PointerMoved(pos2(275.0, 150.0))],
        Modifiers::NONE,
    );
    let (_, escape) = h.frame(vec![key(Key::Escape)], Modifiers::NONE);
    assert!(escape.contains(&EditRequest::CancelPreview), "{escape:?}");
    let (_, release) = h.frame(
        vec![button(
            pos2(275.0, 150.0),
            PointerButton::Primary,
            false,
            Modifiers::NONE,
        )],
        Modifiers::NONE,
    );
    assert!(
        !release
            .iter()
            .any(|r| matches!(r, EditRequest::CommitFace { .. }))
    );
}

#[test]
fn face_mode_without_a_face_still_moves_the_object() {
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    h.hover();
    h.frame(vec![key(Key::Num2)], Modifiers::NONE);
    let requests = h.drag(
        pos2(245.0, 150.0),
        &[pos2(255.0, 150.0), pos2(285.0, 150.0)],
        Modifiers::NONE,
    );
    assert!(
        matches!(requests.last(), Some(EditRequest::Commit { .. })),
        "{requests:?}"
    );
}

mod elements;
mod focus;
mod gizmo_speech;
mod keyboard;
mod mirror_plane;
mod multi;
mod operators;

fn view_keymap(edit: impl FnOnce(&mut crate::keymap::Keymap)) -> crate::keymap::Keymap {
    let mut keymap = crate::keymap::Keymap::default();
    edit(&mut keymap);
    keymap
}

fn plain(key: Key) -> egui::KeyboardShortcut {
    egui::KeyboardShortcut::new(Modifiers::NONE, key)
}

#[test]
fn a_rebound_tool_key_replaces_the_old_one() {
    use crate::commands::Command;
    let mut h = Harness::new();
    h.panel.set_keys(&view_keymap(|k| {
        k.bind(Command::ToolRotate, plain(Key::G)).unwrap();
    }));
    h.hover();
    h.frame(vec![key(Key::E)], Modifiers::NONE);
    assert_eq!(h.panel.tool, GizmoMode::Move, "E is free now");
    h.frame(vec![key(Key::G)], Modifiers::NONE);
    assert_eq!(h.panel.tool, GizmoMode::Rotate);
}

#[test]
fn an_unbound_view_key_does_nothing_and_delete_can_move() {
    use crate::commands::Command;
    let mut h = Harness::new();
    h.selection = Some(h.cube);
    h.panel.set_keys(&view_keymap(|k| {
        k.unbind(Command::ToolScale);
        k.bind(Command::DeleteSelection, plain(Key::X)).unwrap();
    }));
    h.hover();
    h.frame(vec![key(Key::R)], Modifiers::NONE);
    assert_eq!(h.panel.tool, GizmoMode::Move);
    let (_, requests) = h.frame(vec![key(Key::Delete)], Modifiers::NONE);
    assert!(requests.is_empty());
    let (_, requests) = h.frame(vec![key(Key::X)], Modifiers::NONE);
    assert_eq!(requests, vec![EditRequest::Remove(h.cube)]);
}

#[test]
fn a_rebound_operator_key_starts_the_operator() {
    use crate::commands::Command;
    let mut h = face_harness();
    h.panel.set_keys(&view_keymap(|k| {
        k.bind(Command::Inset, plain(Key::J)).unwrap();
    }));
    h.frame(vec![key(Key::I)], Modifiers::NONE);
    assert!(h.panel.modal.is_none(), "I is free now");
    h.frame(vec![key(Key::J)], Modifiers::NONE);
    assert_eq!(h.panel.modal.as_ref().map(|m| m.op), Some(MeshOp::Inset));
}

#[test]
fn a_queued_command_runs_on_the_next_frame_and_only_if_the_view_is_drawn() {
    use crate::commands::Command;
    let mut h = Harness::new();
    h.frame(vec![], Modifiers::NONE);
    h.panel.queue(Command::ToolScale);
    h.panel.queue(Command::Save); // not a view command: ignored
    h.frame(vec![], Modifiers::NONE);
    assert_eq!(h.panel.tool, GizmoMode::Scale, "no hover needed");
    // Queued while the view was off screen: forgotten, not fired when it comes back.
    h.panel.begin_frame();
    h.panel.begin_frame();
    h.panel.queue(Command::ToolRotate);
    h.panel.begin_frame();
    h.frame(vec![], Modifiers::NONE);
    assert_eq!(h.panel.tool, GizmoMode::Scale);
}

#[test]
fn a_queued_operator_starts_at_the_middle_of_the_view() {
    use crate::commands::Command;
    let mut h = face_harness();
    h.panel.queue(Command::Bevel);
    h.frame(vec![], Modifiers::NONE);
    let modal = h.panel.modal.as_ref().expect("bevel started");
    assert_eq!(modal.op, MeshOp::Bevel);
}
