//! The editor with a simulated mouse: the events go through egui as a real mouse's would.

use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect, Vec2};
use space3d_compositor::{BlendMode, Graph, Look, NodeId, NodeKind};

use super::*;
use crate::composite_panel::CompositePanel;

struct Rig {
    ctx: Context,
    panel: CompositePanel,
}

impl Rig {
    fn new() -> Self {
        let mut rig = Self {
            ctx: Context::default(),
            panel: CompositePanel::default(),
        };
        rig.frame(vec![]);
        rig
    }

    fn frame(&mut self, events: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 500.0))),
            events,
            ..RawInput::default()
        };
        let panel = &mut self.panel;
        let mut out = self.ctx.run_ui(input, |ui| panel.show_graph(ui));
        out.textures_delta.clear();
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Where a node is on screen.
    fn rect(&self, id: NodeId) -> Rect {
        let node = self.panel.graph.node(id).unwrap();
        Rect::from_min_size(
            self.panel.canvas.origin + Vec2::from(node.position) + self.panel.canvas.pan,
            node_size(&node.kind),
        )
    }

    fn click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![Self::button(at, true)]);
        self.frame(vec![Self::button(at, false)]);
        self.frame(vec![]);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![Self::button(from, true)]);
        self.frame(vec![Event::PointerMoved(from.lerp(to, 0.5))]);
        self.frame(vec![Event::PointerMoved(to)]);
        self.frame(vec![Self::button(to, false)]);
        self.frame(vec![]);
    }

    fn ids(&self) -> Vec<NodeId> {
        let graph = &self.panel.graph;
        graph.order_for(graph.output().unwrap())
    }
}

#[test]
fn ports_sit_on_the_edges_and_a_drop_snaps_to_the_nearest_input() {
    let mut graph = Graph::empty();
    let mix = graph.add(NodeKind::Mix {
        mode: BlendMode::Add,
        factor: 0.5,
    });
    let rect = Rect::from_min_size(
        Pos2::new(100.0, 50.0),
        node_size(&graph.node(mix).unwrap().kind),
    );
    assert_eq!(input_port(rect, 0).x, rect.left());
    assert_eq!(output_port(rect).x, rect.right());
    assert!(input_port(rect, 1).y > input_port(rect, 0).y);
    assert!(input_port(rect, 1).y < rect.bottom());
    let rects = [(mix, rect)];
    let near = input_port(rect, 1) + Vec2::new(-6.0, 3.0);
    assert_eq!(input_at(&graph, &rects, near), Some((mix, 1)));
    assert_eq!(input_at(&graph, &rects, rect.center()), None);
    assert_eq!(input_at(&graph, &rects, output_port(rect)), None);
}

#[test]
fn dragging_from_an_output_to_an_input_links_and_asks_for_a_new_image() {
    let mut rig = Rig::new();
    let ids = rig.ids();
    let mix = rig.panel.graph.add(NodeKind::Mix {
        mode: BlendMode::Add,
        factor: 0.5,
    });
    rig.panel.graph.set_position(mix, [20.0, 150.0]).unwrap();
    rig.frame(vec![]);
    let (from, to) = (output_port(rig.rect(ids[0])), input_port(rig.rect(mix), 1));
    rig.drag(from, to);
    assert_eq!(rig.panel.graph.node(mix).unwrap().inputs[1], Some(ids[0]));
    assert_eq!(rig.panel.revision, 1);
    // A drop on nothing changes nothing.
    rig.drag(from, Pos2::new(600.0, 450.0));
    assert_eq!(rig.panel.revision, 1);
    assert_eq!(rig.panel.canvas.link_from, None);
}

#[test]
fn a_link_that_would_make_a_loop_is_refused_with_a_notice() {
    let mut rig = Rig::new();
    let ids = rig.ids(); // source, exposure, saturation, output
    let before = rig.panel.graph.clone();
    rig.drag(
        output_port(rig.rect(ids[2])),
        input_port(rig.rect(ids[1]), 0),
    );
    assert_eq!(rig.panel.graph, before);
    assert_eq!(rig.panel.revision, 0);
    assert_eq!(rig.panel.canvas.notice, Some(CompositeText::Cycle));
}

#[test]
fn clicking_a_linked_input_unlinks_it() {
    let mut rig = Rig::new();
    let ids = rig.ids();
    rig.click(input_port(rig.rect(ids[1]), 0));
    assert_eq!(rig.panel.graph.node(ids[1]).unwrap().inputs[0], None);
    assert_eq!(rig.panel.revision, 1);
    // Clicking a free input does nothing.
    rig.click(input_port(rig.rect(ids[1]), 0));
    assert_eq!(rig.panel.revision, 1);
}

#[test]
fn dragging_a_title_moves_the_node_without_asking_for_a_new_image() {
    let mut rig = Rig::new();
    let ids = rig.ids();
    let rect = rig.rect(ids[1]);
    let grab = rect.left_top() + Vec2::new(30.0, 10.0);
    let before = rig.panel.graph.node(ids[1]).unwrap().position;
    rig.drag(grab, grab + Vec2::new(40.0, 60.0));
    let after = rig.panel.graph.node(ids[1]).unwrap().position;
    assert!(
        (after[0] - before[0] - 40.0).abs() < 8.0,
        "{before:?} -> {after:?}"
    );
    assert!(
        (after[1] - before[1] - 60.0).abs() < 8.0,
        "{before:?} -> {after:?}"
    );
    assert_eq!(rig.panel.revision, 0);
    assert_eq!(rig.panel.canvas.selected, Some(ids[1]));
}

#[test]
fn the_cross_deletes_a_node_and_frees_what_it_fed_but_the_output_has_none() {
    let mut rig = Rig::new();
    let ids = rig.ids();
    let rect = rig.rect(ids[1]);
    rig.click(rect.right_top() + Vec2::new(-12.0, 11.0));
    assert!(rig.panel.graph.node(ids[1]).is_none());
    assert_eq!(rig.panel.graph.node(ids[2]).unwrap().inputs[0], None);
    assert_eq!(rig.panel.revision, 1);
    // The output node has no cross: the same spot on it deletes nothing.
    let rect = rig.rect(ids[3]);
    rig.click(rect.right_top() + Vec2::new(-12.0, 11.0));
    assert!(rig.panel.graph.node(ids[3]).is_some());
}

#[test]
fn dragging_the_background_pans_and_a_double_click_comes_back() {
    let mut rig = Rig::new();
    let start = rig.panel.canvas.origin + Vec2::new(300.0, 300.0);
    rig.drag(start, start + Vec2::new(-50.0, -20.0));
    let pan = rig.panel.canvas.pan;
    assert!(
        (pan.x + 50.0).abs() < 8.0 && (pan.y + 20.0).abs() < 8.0,
        "{pan:?}"
    );
    assert_eq!(rig.panel.revision, 0);
    rig.click(start);
    rig.frame(vec![Rig::button(start, true)]);
    rig.frame(vec![Rig::button(start, false)]);
    assert_eq!(rig.panel.canvas.pan, Vec2::ZERO);
}

#[test]
fn a_node_added_at_a_screen_point_lands_there_whatever_the_pan() {
    let mut rig = Rig::new();
    rig.panel.canvas.pan = Vec2::new(-30.0, 12.0);
    let at = rig.panel.canvas.origin + Vec2::new(200.0, 250.0);
    let CompositePanel { graph, canvas, .. } = &mut rig.panel;
    canvas.add(graph, NodeKind::Exposure { stops: 1.0 }, at);
    let id = canvas.selected.unwrap();
    rig.frame(vec![]);
    assert_eq!(rig.rect(id).min, at);
}

#[test]
fn the_menu_offers_an_output_only_when_the_graph_has_none() {
    let mut graph = Graph::default();
    assert!(!addable(&graph).contains(&NodeKind::Output));
    let output = graph.output().unwrap();
    graph.remove(output).unwrap();
    assert!(addable(&graph).contains(&NodeKind::Output));
}

/// Row of the open list (counted from the button, whose own row is 0) that holds the depth.
const ROW: f32 = 2.0;

#[test]
fn a_source_node_chooses_what_it_reads_from_a_list() {
    let mut rig = Rig::new();
    let source = rig.ids()[0];
    let name = |rig: &Rig| match &rig.panel.graph.node(source).unwrap().kind {
        NodeKind::Source { name } => name.clone(),
        other => panic!("not a source: {other:?}"),
    };
    assert_eq!(name(&rig), "image");
    // The list sits in the body of the node, right of the label.
    let rect = rig.rect(source);
    let combo = rect.min + Vec2::new(rect.width() * 0.6, HEADER_H + 14.0);
    rig.click(combo);
    assert!(egui::Popup::is_any_open(&rig.ctx), "the list is open");
    // Its entries come one under the other, in the order of `SOURCE_NAMES`: row 1 is the image, row 2 the depth.
    rig.click(combo + Vec2::new(0.0, 20.0 * ROW));
    assert_eq!(name(&rig), "depth", "row {ROW}");
    assert_eq!(rig.panel.revision, 1, "one undoable step");
    assert!(!egui::Popup::is_any_open(&rig.ctx), "the list closed");
}

#[test]
fn a_glare_can_be_added_and_its_box_holds_the_streak_settings() {
    let mut rig = Rig::new();
    let glare = NodeKind::glare();
    assert!(addable(&rig.panel.graph).contains(&glare));
    let at = rig.panel.canvas.origin + Vec2::new(300.0, 150.0);
    let CompositePanel { graph, canvas, .. } = &mut rig.panel;
    canvas.add(graph, glare.clone(), at);
    rig.frame(vec![]);
    rig.frame(vec![]);
    let mut bloom = glare.clone();
    if let NodeKind::Glare { mode, .. } = &mut bloom {
        *mode = space3d_compositor::GlareMode::Bloom;
    }
    // Streaks add the angle and the number of directions.
    assert!(node_size(&glare).y > node_size(&bloom).y + 40.0);
    assert!(node_size(&bloom).y > node_size(&NodeKind::Exposure { stops: 0.0 }).y);
}

#[test]
fn the_lens_and_film_nodes_can_be_added_and_each_box_fits_its_settings() {
    let rig = Rig::new();
    let kinds = [
        NodeKind::vignette(),
        NodeKind::chromatic_aberration(),
        NodeKind::grain(),
        NodeKind::sharpen(),
    ];
    let one_row = node_size(&NodeKind::chromatic_aberration()).y;
    for kind in &kinds {
        assert!(addable(&rig.panel.graph).contains(kind));
        assert!(!crate::strings::composite_node(kind).is_empty());
        assert!(node_size(kind).y >= one_row);
    }
    // One row per setting: the grain has three, the vignette and the sharpening two.
    assert!(node_size(&NodeKind::grain()).y > node_size(&NodeKind::vignette()).y);
    assert!(node_size(&NodeKind::vignette()).y > one_row);
    assert_eq!(
        node_size(&NodeKind::vignette()).y,
        node_size(&NodeKind::sharpen()).y
    );
}

#[test]
fn the_depth_nodes_can_be_added_have_two_ports_and_a_box_that_fits_their_settings() {
    let rig = Rig::new();
    let (dof, fog) = (NodeKind::depth_of_field(), NodeKind::depth_fog());
    for kind in [&dof, &fog] {
        assert!(addable(&rig.panel.graph).contains(kind));
        assert!(!crate::strings::composite_node(kind).is_empty());
        assert_eq!(kind.input_count(), 2);
    }
    // Two settings and the line naming the depth input; the fog has four settings.
    assert!(node_size(&fog).y > node_size(&dof).y);
    assert!(node_size(&dof).y > node_size(&NodeKind::vignette()).y);
}

mod curve_editor;
mod gradient_editor;
mod lut_editor;
mod mask_editor;
mod paint_editor;

#[test]
fn the_nodes_of_every_look_sit_apart_on_the_canvas_and_the_editor_draws_them_unchanged() {
    for look in Look::ALL {
        let mut rig = Rig::new();
        rig.panel.graph = look.graph();
        rig.frame(vec![]);
        rig.frame(vec![]);
        assert_eq!(rig.panel.graph, look.graph(), "{}", look.id());
        let rects: Vec<Rect> = rig.ids().into_iter().map(|id| rig.rect(id)).collect();
        assert_eq!(rects.len(), look.graph().nodes().len());
        for (i, a) in rects.iter().enumerate() {
            for b in &rects[i + 1..] {
                assert!(!a.intersects(*b), "{}: {a:?} over {b:?}", look.id());
            }
        }
    }
}
