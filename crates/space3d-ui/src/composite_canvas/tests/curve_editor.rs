//! The curve square with a simulated mouse.

use egui::{Event, PointerButton, Pos2, Rect};
use space3d_compositor::{Curve, Graph, NodeId, NodeKind};

use super::Rig;
use crate::composite_canvas::{addable, curves};
use crate::composite_panel::CompositePanel;

/// A rig with one curves node, drawn, and where its square is.
fn rig_with_curves() -> (Rig, NodeId, Rect) {
    let mut rig = Rig::new();
    let at = rig.panel.canvas.origin + egui::vec2(240.0, 10.0);
    let CompositePanel { graph, canvas, .. } = &mut rig.panel;
    canvas.add(graph, NodeKind::curves(), at);
    let id = canvas.selected.unwrap();
    rig.frame(vec![]);
    rig.frame(vec![]);
    let square = rig
        .ctx
        .data(|d| d.get_temp::<Rect>(curves::square_id(id)))
        .expect("the square was drawn");
    (rig, id, square)
}

impl Rig {
    /// Two quick clicks on the same spot.
    fn double_click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        for _ in 0..2 {
            self.frame(vec![Rig::button(at, true)]);
            self.frame(vec![Rig::button(at, false)]);
        }
        self.frame(vec![]);
    }
}

fn point(square: Rect, p: [f32; 2]) -> Pos2 {
    Pos2::new(
        square.left() + p[0] * square.width(),
        square.bottom() - p[1] * square.height(),
    )
}

fn channels(rig: &Rig, id: NodeId) -> [Curve; 4] {
    match &rig.panel.graph.node(id).unwrap().kind {
        NodeKind::Curves {
            master,
            red,
            green,
            blue,
        } => [master, red, green, blue].map(Clone::clone),
        other => panic!("not curves: {other:?}"),
    }
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 0.03 && (a[1] - b[1]).abs() < 0.03
}

#[test]
fn the_square_is_inside_its_node_and_the_node_is_taller_than_a_plain_one() {
    let (rig, id, square) = rig_with_curves();
    assert!(rig.rect(id).contains_rect(square), "{square:?}");
    assert!(square.width() > 100.0 && (square.width() - square.height()).abs() < 1.0);
    assert!(curves::BODY_HEIGHT > square.height());
}

#[test]
fn a_click_on_empty_space_adds_a_point_there_in_the_master_curve() {
    let (mut rig, id, square) = rig_with_curves();
    rig.click(point(square, [0.5, 0.8]));
    let [master, red, ..] = channels(&rig, id);
    assert_eq!(master.points.len(), 3);
    assert!(near(master.points[1], [0.5, 0.8]), "{:?}", master.points);
    assert_eq!(red, Curve::identity(), "the other curves are left alone");
    assert!(rig.panel.revision >= 1, "a new image is asked for");
}

#[test]
fn dragging_a_point_moves_it_and_keeps_the_order() {
    let (mut rig, id, square) = rig_with_curves();
    // The end point (1, 1) goes down to (1, 0.4); the first one stays.
    rig.drag(point(square, [1.0, 1.0]), point(square, [1.0, 0.4]));
    let [master, ..] = channels(&rig, id);
    assert_eq!(master.points.len(), 2);
    assert!(near(master.points[1], [1.0, 0.4]), "{:?}", master.points);
    assert_eq!(master.points[0], [0.0, 0.0]);
    // Dragged past its neighbour, a point stops short of it.
    rig.click(point(square, [0.5, 0.5]));
    rig.drag(point(square, [0.5, 0.5]), point(square, [1.5, 0.5]));
    let [master, ..] = channels(&rig, id);
    let xs: Vec<f32> = master.points.iter().map(|p| p[0]).collect();
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
    assert_eq!(master.points.len(), 3);
    // And the other way: past the first point, it stops short of it.
    rig.drag(
        point(square, xs_point(&master, 1)),
        point(square, [-0.5, 0.5]),
    );
    let [master, ..] = channels(&rig, id);
    let xs: Vec<f32> = master.points.iter().map(|p| p[0]).collect();
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
    assert_eq!(master.points[0], [0.0, 0.0], "the first point stayed");
    assert_eq!(master.points.len(), 3);
}

fn xs_point(curve: &Curve, i: usize) -> [f32; 2] {
    curve.points[i]
}

#[test]
fn a_double_click_or_a_right_click_removes_a_point_but_two_always_stay() {
    let (mut rig, id, square) = rig_with_curves();
    rig.click(point(square, [0.3, 0.6]));
    rig.click(point(square, [0.7, 0.4]));
    assert_eq!(channels(&rig, id)[0].points.len(), 4);
    // Double-click on the first one.
    let at = point(square, [0.3, 0.6]);
    rig.double_click(at);
    assert_eq!(channels(&rig, id)[0].points.len(), 3);
    // Right-click on the second one.
    let at = point(square, [0.7, 0.4]);
    rig.frame(vec![Event::PointerMoved(at)]);
    let secondary = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    rig.frame(vec![secondary(true)]);
    rig.frame(vec![secondary(false)]);
    rig.frame(vec![]);
    assert_eq!(channels(&rig, id)[0].points.len(), 2);
    // Only the end points are left: they cannot be removed.
    let end = point(square, [1.0, 1.0]);
    rig.double_click(end);
    assert_eq!(channels(&rig, id)[0].points.len(), 2);
}

#[test]
fn the_chosen_channel_is_the_one_that_is_edited() {
    let (mut rig, id, square) = rig_with_curves();
    rig.ctx
        .data_mut(|d| d.insert_temp(egui::Id::new(("composite-curve-channel", id.0)), 1usize));
    rig.click(point(square, [0.5, 0.8]));
    let [master, red, green, blue] = channels(&rig, id);
    assert_eq!(red.points.len(), 3, "red was edited");
    assert_eq!(
        [master, green, blue],
        [Curve::identity(), Curve::identity(), Curve::identity()]
    );
}

#[test]
fn the_curves_and_split_toning_nodes_are_offered_by_the_menu_and_start_neutral() {
    let graph = Graph::default();
    let offered = addable(&graph);
    assert!(offered.contains(&NodeKind::curves()));
    assert!(offered.contains(&NodeKind::split_tone()));
    let NodeKind::Curves { master, .. } = NodeKind::curves() else {
        unreachable!()
    };
    assert!(master.is_identity());
}
