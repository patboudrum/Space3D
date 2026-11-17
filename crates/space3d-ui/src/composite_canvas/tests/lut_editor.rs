//! The LUT node's file field with simulated typing.

use egui::{Event, Key, Modifiers, Vec2};
use space3d_compositor::{NodeId, NodeKind};

use super::Rig;
use crate::composite_canvas::{HEADER_H, addable, node_size};
use crate::composite_panel::CompositePanel;

fn path(rig: &Rig, id: NodeId) -> String {
    match &rig.panel.graph.node(id).unwrap().kind {
        NodeKind::Lut { path, .. } => path.clone(),
        other => panic!("not a LUT node: {other:?}"),
    }
}

fn rig_with_lut() -> (Rig, NodeId) {
    let mut rig = Rig::new();
    let at = rig.panel.canvas.origin + Vec2::new(240.0, 10.0);
    let CompositePanel { graph, canvas, .. } = &mut rig.panel;
    canvas.add(graph, NodeKind::lut(), at);
    let id = canvas.selected.unwrap();
    rig.frame(vec![]);
    rig.frame(vec![]);
    (rig, id)
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn the_node_is_offered_and_its_box_holds_two_rows() {
    let rig = Rig::new();
    assert!(addable(&rig.panel.graph).contains(&NodeKind::lut()));
    assert!(!crate::strings::composite_node(&NodeKind::lut()).is_empty());
    assert!(node_size(&NodeKind::lut()).y > node_size(&NodeKind::Exposure { stops: 0.0 }).y);
}

#[test]
fn a_typed_path_reaches_the_graph_only_when_confirmed() {
    let (mut rig, id) = rig_with_lut();
    let revision = rig.panel.revision;
    // The field is the first row, right of its label.
    let rect = rig.rect(id);
    let field = rect.min + Vec2::new(rect.width() * 0.7, HEADER_H + 14.0);
    rig.click(field);
    rig.frame(vec![Event::Text("/looks/teal.cube".into())]);
    rig.frame(vec![]);
    assert_eq!(path(&rig, id), "", "half-typed paths are not evaluated");
    assert_eq!(rig.panel.revision, revision);
    rig.frame(vec![key(Key::Enter)]);
    rig.frame(vec![]);
    assert_eq!(path(&rig, id), "/looks/teal.cube");
    assert_eq!(rig.panel.revision, revision + 1, "one undoable step");
    // Drawing again changes nothing.
    rig.frame(vec![]);
    assert_eq!(rig.panel.revision, revision + 1);
}
